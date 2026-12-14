//! Physics-inspired digital twin for ultrasonic pulse-velocity NDT.
//!
//! Each scenario models a through-transmission scan over a rectangular slab
//! grid.  A healthy baseline profile is measured on a pristine slab, then a
//! defect is applied to the local wave velocity and/or attenuation, Gaussian
//! measurement noise is added, every grid point is encoded as a real
//! `granite-protocol` ultrasound packet, passed through the impaired-network
//! model and finally decoded and classified by the production
//! `granite-core::ultrasound` pipeline.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use granite_core::classify::Condition;
use granite_core::rng::Rng;
use granite_core::time::{format_unix_utc, now_unix_s};
use granite_core::ultrasound::{
    analyze_scan, dynamic_modulus_pa, pick_first_arrival, time_of_flight_ns, UsAnalysisConfig,
    UsError, UsPoint, UsReference, UsScan, UsScanAnalysis,
};
use granite_core::us_report::{
    render_us_report_html, render_us_suite_html, write_us_scan_csv, UsAScan, UsGroundTruth,
    UsReportData, UsSuiteEntry,
};
use granite_core::wav::write_wav_f32;
use granite_protocol::{
    encode_ultrasound, PacketHeader, PacketKind, PacketView, UltrasoundShot, HEADER_LEN,
    ULTRASOUND_PAYLOAD_LEN,
};

use crate::material::{Material, GRANITE};
use crate::network::{Datagram, NetworkConfig};

/// Nominal healthy received amplitude (normalised to the ADC full scale).
const BASE_AMPLITUDE: f64 = 0.55;
/// Nominal receiver RMS noise floor.
const BASE_NOISE_RMS: f64 = 0.004;
/// Controller sample rate for the synthetic A-scan trace, Hz.
const ASCAN_RATE_HZ: f64 = 4_000_000.0;
/// Number of samples in the synthetic A-scan trace.
const ASCAN_SAMPLES: usize = 1024;
/// Excitation frequency, Hz.
const TX_FREQ_HZ: f64 = 54_000.0;

/// Error returned by the ultrasonic digital twin.
#[derive(Debug)]
pub enum UsSimError {
    Analysis(UsError),
    EmptyScenario,
    Io(io::Error),
}

impl fmt::Display for UsSimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Analysis(error) => write!(f, "{error}"),
            Self::EmptyScenario => write!(f, "scenario produced no shots"),
            Self::Io(error) => write!(f, "I/O error: {error}"),
        }
    }
}

impl std::error::Error for UsSimError {}

impl From<UsError> for UsSimError {
    fn from(value: UsError) -> Self {
        Self::Analysis(value)
    }
}

impl From<io::Error> for UsSimError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

/// Defect model used by a scenario.  All coordinates are millimetres in the
/// scan grid frame (origin at the slab corner).
#[derive(Clone, Debug)]
pub enum UsDefect {
    None,
    /// Vertical crack plane: reduced velocity and moderate attenuation over a
    /// rectangular footprint.
    Crack {
        x_mm: f64,
        y_mm: f64,
        half_width_mm: f64,
        half_length_mm: f64,
    },
    /// Internal void / inclusion: moderate velocity drop and attenuation.
    Void {
        x_mm: f64,
        y_mm: f64,
        radius_mm: f64,
    },
    /// Horizontal delamination: strong acoustic shadowing with a small
    /// apparent path increase.
    Delamination {
        x_mm: f64,
        y_mm: f64,
        radius_mm: f64,
    },
    /// Slab actually thicker than the nominal path entered by the operator.
    Thickness {
        actual_thickness_mm: f64,
    },
    /// Local loss of acoustic coupling (air gap / dried gel): amplitude-only
    /// attenuation.
    CouplingLoss {
        x_mm: f64,
        y_mm: f64,
        radius_mm: f64,
        loss_db: f64,
    },
}

impl UsDefect {
    pub fn focus_point(&self, default_x_mm: f64, default_y_mm: f64) -> (f64, f64) {
        match self {
            Self::None | Self::Thickness { .. } => (default_x_mm, default_y_mm),
            Self::Crack { x_mm, y_mm, .. }
            | Self::Void { x_mm, y_mm, .. }
            | Self::Delamination { x_mm, y_mm, .. }
            | Self::CouplingLoss { x_mm, y_mm, .. } => (*x_mm, *y_mm),
        }
    }

    pub fn description(&self) -> String {
        match self {
            Self::None => "дефектов нет".to_string(),
            Self::Crack { x_mm, y_mm, .. } => {
                format!("вертикальная трещина в районе ({x_mm:.0}; {y_mm:.0}) мм")
            }
            Self::Void { x_mm, y_mm, .. } => {
                format!("пустота/включение в районе ({x_mm:.0}; {y_mm:.0}) мм")
            }
            Self::Delamination { x_mm, y_mm, .. } => {
                format!("расслоение в районе ({x_mm:.0}; {y_mm:.0}) мм")
            }
            Self::Thickness {
                actual_thickness_mm,
            } => format!(
                "фактическая толщина {actual_thickness_mm:.1} мм при номинальном пути 20 мм"
            ),
            Self::CouplingLoss { x_mm, y_mm, .. } => {
                format!(
                    "локальная потеря акустического контакта в районе ({x_mm:.0}; {y_mm:.0}) мм"
                )
            }
        }
    }
}

/// A fully specified ultrasonic digital-twin scenario.
#[derive(Clone, Debug)]
pub struct UsScenario {
    pub id: String,
    pub title: String,
    pub description: String,
    pub length_mm: f64,
    pub width_mm: f64,
    /// Nominal slab thickness used as the reported path length, mm.
    pub nominal_thickness_mm: f64,
    pub material: Material,
    pub defect: UsDefect,
    pub columns: usize,
    pub rows: usize,
    /// Fixed electronics delay included in every TOF, ns.
    pub delay_ns: f64,
    /// One-sigma TOF noise per point, ns.
    pub tof_noise_ns: f64,
    /// One-sigma relative amplitude noise per point.
    pub amplitude_noise: f64,
    pub noise_rms: f64,
    pub network: NetworkConfig,
    pub expected: Condition,
    pub notes: Vec<String>,
}

/// Result of simulating and analysing one ultrasonic scenario.
#[derive(Clone, Debug)]
pub struct UsScenarioRun {
    pub scenario: UsScenario,
    pub seed: u64,
    pub scan: UsScan,
    pub reference: UsReference,
    pub analysis: UsScanAnalysis,
    pub ascan: UsAScan,
    pub truth: UsGroundTruth,
    pub datagrams: usize,
    pub invalid_packets: u64,
    pub lost_points: usize,
    pub reference_velocity_mps: f64,
    pub nominal_modulus_gpa: f64,
}

/// Options for a batch validation run.
#[derive(Clone, Debug)]
pub struct UsSuiteOptions {
    pub output_dir: PathBuf,
    pub seed: u64,
    pub scenario_ids: Vec<String>,
}

impl Default for UsSuiteOptions {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::from("out/us-suite"),
            seed: 0x5eed_1234,
            scenario_ids: Vec::new(),
        }
    }
}

/// Paths written for one ultrasonic scenario.
#[derive(Clone, Debug)]
pub struct UsBundle {
    pub directory: PathBuf,
    pub report_html: PathBuf,
    pub ascan_wav: PathBuf,
    pub scan_csv: PathBuf,
    pub reference: PathBuf,
    pub summary: PathBuf,
}

/// Result of a batch validation run.
#[derive(Clone, Debug)]
pub struct UsSuiteResult {
    pub entries: Vec<UsSuiteEntry>,
    pub index_path: PathBuf,
    pub lab_path: PathBuf,
    pub lab3d_path: PathBuf,
    pub matched: usize,
}

struct PointEffects {
    velocity_drop: f64,
    attenuation_db: f64,
    actual_thickness_mm: f64,
}

fn effects(scenario: &UsScenario, x_mm: f64, y_mm: f64) -> PointEffects {
    let mut effects = PointEffects {
        velocity_drop: 0.0,
        attenuation_db: 0.0,
        actual_thickness_mm: scenario.nominal_thickness_mm,
    };
    match &scenario.defect {
        UsDefect::None => {}
        UsDefect::Crack {
            x_mm: cx,
            y_mm: cy,
            half_width_mm,
            half_length_mm,
        } => {
            if (x_mm - cx).abs() <= *half_width_mm && (y_mm - cy).abs() <= *half_length_mm {
                effects.velocity_drop = 0.15;
                effects.attenuation_db = 13.0;
            }
        }
        UsDefect::Void {
            x_mm: cx,
            y_mm: cy,
            radius_mm,
        } => {
            let distance = ((x_mm - cx).powi(2) + (y_mm - cy).powi(2)).sqrt();
            if distance <= *radius_mm {
                effects.velocity_drop = 0.12;
                effects.attenuation_db = 11.0;
            }
        }
        UsDefect::Delamination {
            x_mm: cx,
            y_mm: cy,
            radius_mm,
        } => {
            let distance = ((x_mm - cx).powi(2) + (y_mm - cy).powi(2)).sqrt();
            if distance <= *radius_mm {
                effects.velocity_drop = 0.04;
                effects.attenuation_db = 32.0;
            }
        }
        UsDefect::Thickness {
            actual_thickness_mm,
        } => {
            effects.actual_thickness_mm = *actual_thickness_mm;
            let ratio = actual_thickness_mm / scenario.nominal_thickness_mm;
            effects.attenuation_db = 20.0 * (ratio - 1.0);
        }
        UsDefect::CouplingLoss {
            x_mm: cx,
            y_mm: cy,
            radius_mm,
            loss_db,
        } => {
            let distance = ((x_mm - cx).powi(2) + (y_mm - cy).powi(2)).sqrt();
            if distance <= *radius_mm {
                effects.attenuation_db = *loss_db;
            }
        }
    }
    effects
}

/// Longitudinal wave velocity of a material, m/s.
pub fn material_velocity_mps(material: &Material) -> f64 {
    let lambda = material.youngs_modulus_pa * material.poisson_ratio
        / ((1.0 + material.poisson_ratio) * (1.0 - 2.0 * material.poisson_ratio));
    let mu = material.youngs_modulus_pa / (2.0 * (1.0 + material.poisson_ratio));
    ((lambda + 2.0 * mu) / material.density_kg_m3).sqrt()
}

#[allow(clippy::too_many_arguments)]
fn synthesize_point(
    scenario: &UsScenario,
    x_mm: f64,
    y_mm: f64,
    use_defect: bool,
    noise_rms: f64,
    tof_noise_ns: f64,
    amplitude_noise: f64,
    rng: &mut Rng,
) -> UsPoint {
    let velocity = material_velocity_mps(&scenario.material);
    let effects = if use_defect {
        effects(scenario, x_mm, y_mm)
    } else {
        PointEffects {
            velocity_drop: 0.0,
            attenuation_db: 0.0,
            actual_thickness_mm: scenario.nominal_thickness_mm,
        }
    };
    let effective_velocity = velocity * (1.0 - effects.velocity_drop);
    let travel_ns = time_of_flight_ns(effects.actual_thickness_mm * 1.0e-3, effective_velocity);
    let tof_ns = (travel_ns + scenario.delay_ns + rng.normal() * tof_noise_ns).max(1.0);
    let attenuate = 10.0_f64.powf(-effects.attenuation_db / 20.0);
    let amplitude =
        (BASE_AMPLITUDE * attenuate * (1.0 + rng.normal() * amplitude_noise)).clamp(0.001, 0.99);
    UsPoint {
        x_mm,
        y_mm,
        path_mm: scenario.nominal_thickness_mm,
        tof_ns,
        amplitude,
        noise_rms,
        gain_db: 66.0,
        temperature_c: 21.5,
        tx_freq_hz: TX_FREQ_HZ,
        n_averages: 32,
        usable: true,
    }
}

fn scenario_base(id: &str, title: &str, description: &str) -> UsScenario {
    UsScenario {
        id: id.to_string(),
        title: title.to_string(),
        description: description.to_string(),
        length_mm: 600.0,
        width_mm: 400.0,
        nominal_thickness_mm: 20.0,
        material: GRANITE,
        defect: UsDefect::None,
        columns: 11,
        rows: 7,
        delay_ns: 120.0,
        tof_noise_ns: 8.0,
        amplitude_noise: 0.02,
        noise_rms: BASE_NOISE_RMS,
        network: NetworkConfig::clean(),
        expected: Condition::Healthy,
        notes: Vec::new(),
    }
}

/// All built-in ultrasonic validation scenarios.
pub fn catalog() -> Vec<UsScenario> {
    let mut healthy = scenario_base(
        "healthy",
        "Здоровая плита",
        "Чистая плита 600×400×20 мм, равномерный акустический контакт.",
    );
    healthy.notes = vec![
        "Скорость продольной волны вычислена из E=50 ГПа, ρ=2700 кг/м³, ν=0.25 (≈4714 м/с)."
            .to_string(),
        "Сетка сканирования 11×7 точек, путь 20 мм, задержка электроники 120 нс.".to_string(),
    ];

    let mut noisy = scenario_base(
        "healthy-noisy",
        "Здоровая плита, повышенный шум",
        "Та же плита, но шум измерения TOF и амплитуды увеличен в 3 раза.",
    );
    noisy.tof_noise_ns = 25.0;
    noisy.amplitude_noise = 0.06;
    noisy.noise_rms = 0.006;
    noisy.notes = vec!["Проверка устойчивости классификатора к шуму измерения.".to_string()];

    let mut lossy = scenario_base(
        "lossy-link",
        "Здоровая плита, потери в Wi-Fi",
        "Здоровая плита, но 8% UDP-пакетов теряются, 4% повреждены, есть переупорядочивание.",
    );
    lossy.network = NetworkConfig {
        loss: 0.08,
        corrupt: 0.04,
        duplicate: 0.03,
        jitter_ms: 5.0,
        reorder: 0.15,
        base_latency_ms: 12.0,
        ..NetworkConfig::default()
    };
    lossy.notes = vec![
        "Проверка протокола: потерянные точки должны учитываться как пропуски, а не как аномалии."
            .to_string(),
    ];

    let mut crack = scenario_base(
        "crack",
        "Трещина",
        "Вертикальная трещина 70×180 мм в центре плиты: скорость ниже на 15%, амплитуда на 13 дБ.",
    );
    crack.defect = UsDefect::Crack {
        x_mm: 300.0,
        y_mm: 200.0,
        half_width_mm: 35.0,
        half_length_mm: 90.0,
    };
    crack.expected = Condition::Defect;

    let mut void = scenario_base(
        "void",
        "Пустота",
        "Внутренняя пустота радиусом 60 мм: скорость ниже на 12%, амплитуда на 11 дБ.",
    );
    void.defect = UsDefect::Void {
        x_mm: 180.0,
        y_mm: 140.0,
        radius_mm: 60.0,
    };
    void.expected = Condition::Defect;

    let mut delamination = scenario_base(
        "delamination",
        "Расслоение",
        "Горизонтальное расслоение радиусом 65 мм: сильная акустическая тень (32 дБ) и рост TOF на 4%.",
    );
    delamination.defect = UsDefect::Delamination {
        x_mm: 420.0,
        y_mm: 250.0,
        radius_mm: 65.0,
    };
    delamination.expected = Condition::Defect;

    let mut thick = scenario_base(
        "thickness-plus",
        "Плита толще номинала",
        "Фактическая толщина 22 мм, но оператор ввёл номинальный путь 20 мм.",
    );
    thick.defect = UsDefect::Thickness {
        actual_thickness_mm: 22.0,
    };
    thick.expected = Condition::Suspect;
    thick.notes = vec![
        "Кажущееся снижение скорости ≈ 9% — подозрение, а не подтверждённый дефект.".to_string(),
    ];

    let mut coupling = scenario_base(
        "coupling-loss",
        "Потеря акустического контакта",
        "Локальный участок без геля радиусом 90 мм: амплитуда ниже на 22 дБ, скорость в норме.",
    );
    coupling.defect = UsDefect::CouplingLoss {
        x_mm: 300.0,
        y_mm: 200.0,
        radius_mm: 90.0,
        loss_db: 22.0,
    };
    coupling.expected = Condition::Suspect;
    coupling.notes = vec![
        "Амплитудная аномалия без изменения скорости должна трактоваться как подозрение на контакт."
            .to_string(),
    ];

    vec![
        healthy,
        noisy,
        lossy,
        crack,
        void,
        delamination,
        thick,
        coupling,
    ]
}

/// Find a scenario by id.
pub fn find(id: &str) -> Option<UsScenario> {
    catalog().into_iter().find(|scenario| scenario.id == id)
}

fn transmit_shots(
    shots: &[(u32, UltrasoundShot)],
    config: &NetworkConfig,
    rng: &mut Rng,
) -> Vec<Datagram> {
    let mut datagrams = Vec::new();
    let mut buffer = vec![0u8; HEADER_LEN + ULTRASOUND_PAYLOAD_LEN + 8];
    let interval_s = 0.002_f64; // 2 ms between grid points
    for (index, (sequence, shot)) in shots.iter().enumerate() {
        let timestamp_ns = (*sequence as u64) * 2_000_000;
        let header = PacketHeader::ultrasound(*sequence, config.device_id, timestamp_ns);
        let written = match encode_ultrasound(&header, shot, &mut buffer) {
            Ok(written) => written,
            Err(_) => continue,
        };
        let mut bytes = buffer[..written].to_vec();
        if config.corrupt > 0.0 && rng.chance(config.corrupt) {
            let position = rng.index(bytes.len());
            bytes[position] ^= 0x5a;
        }
        let nominal = config.base_latency_ms / 1000.0 + index as f64 * interval_s;
        let mut jitter = 0.0;
        if config.jitter_ms > 0.0 {
            jitter = rng.normal() * config.jitter_ms / 1000.0;
            jitter = jitter.clamp(
                -3.0 * config.jitter_ms / 1000.0,
                3.0 * config.jitter_ms / 1000.0,
            );
        }
        let mut arrival = nominal + jitter;
        if config.reorder > 0.0 && rng.chance(config.reorder) {
            arrival += interval_s * rng.range(1.0, 3.0);
        }
        let dropped = config.loss > 0.0 && rng.chance(config.loss);
        if !dropped {
            datagrams.push(Datagram {
                sequence: *sequence,
                arrival_s: arrival,
                bytes: bytes.clone(),
            });
            if config.duplicate > 0.0 && rng.chance(config.duplicate) {
                datagrams.push(Datagram {
                    sequence: *sequence,
                    arrival_s: arrival + 0.0004,
                    bytes,
                });
            }
        }
    }
    datagrams.sort_by(|a, b| {
        a.arrival_s
            .partial_cmp(&b.arrival_s)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    datagrams
}

struct ReceiveShots {
    shots: Vec<(u32, UltrasoundShot)>,
    invalid_packets: u64,
}

fn receive_shots(datagrams: &[Datagram]) -> ReceiveShots {
    let mut shots = Vec::new();
    let mut invalid_packets = 0u64;
    let mut seen = HashSet::new();
    for datagram in datagrams {
        match PacketView::decode(&datagram.bytes) {
            Ok(view) => {
                if view.header.kind != PacketKind::Ultrasound {
                    invalid_packets += 1;
                    continue;
                }
                match view.ultrasound() {
                    Ok(shot) => {
                        if seen.insert(view.header.sequence) {
                            shots.push((view.header.sequence, shot));
                        }
                    }
                    Err(_) => invalid_packets += 1,
                }
            }
            Err(_) => invalid_packets += 1,
        }
    }
    shots.sort_by_key(|(sequence, _)| *sequence);
    ReceiveShots {
        shots,
        invalid_packets,
    }
}

fn synthesize_ascan(scenario: &UsScenario, rng: &mut Rng, label: String) -> (UsAScan, f64) {
    let velocity = material_velocity_mps(&scenario.material);
    let (x_mm, y_mm) = scenario
        .defect
        .focus_point(scenario.length_mm / 2.0, scenario.width_mm / 2.0);
    let effects = effects(scenario, x_mm, y_mm);
    let effective_velocity = velocity * (1.0 - effects.velocity_drop);
    let travel_ns = time_of_flight_ns(effects.actual_thickness_mm * 1.0e-3, effective_velocity);
    let true_arrival_s = (travel_ns + scenario.delay_ns) * 1.0e-9;
    let attenuate = 10.0_f64.powf(-effects.attenuation_db / 20.0);
    let amplitude = (BASE_AMPLITUDE * 1.1 * attenuate).clamp(0.01, 0.9);
    let noise_rms = scenario.noise_rms;
    let mut samples = vec![0.0; ASCAN_SAMPLES];
    let burst_cycles = 4.0;
    let burst_duration = burst_cycles / TX_FREQ_HZ;
    for (index, sample) in samples.iter_mut().enumerate() {
        let mut value = noise_rms * rng.normal();
        let t = index as f64 / ASCAN_RATE_HZ - true_arrival_s;
        if t >= 0.0 && t < burst_duration {
            let phase = t / burst_duration;
            let window = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * phase).cos();
            value += amplitude * window * (2.0 * std::f64::consts::PI * TX_FREQ_HZ * t).sin();
        }
        *sample = value;
    }
    let picked = pick_first_arrival(&samples, ASCAN_RATE_HZ, 6.0);
    let ascan = UsAScan {
        sample_rate_hz: ASCAN_RATE_HZ,
        samples,
        picked_arrival_s: picked,
        true_arrival_s: Some(true_arrival_s),
        point_label: label,
    };
    (ascan, true_arrival_s)
}

/// Run one ultrasonic scenario end-to-end.
pub fn run_scenario(scenario: &UsScenario, seed: u64) -> Result<UsScenarioRun, UsSimError> {
    let mut rng = Rng::new(seed);
    let grid = UsScan::new(
        scenario.columns,
        scenario.rows,
        scenario.length_mm,
        scenario.width_mm,
    );

    // 1. Healthy reference measured on a pristine slab of the same material
    //    and geometry.
    let mut reference_rng = Rng::new(seed ^ 0x5555_aaaa_1234_5678);
    let mut reference_points = Vec::new();
    for row in 0..grid.rows {
        for column in 0..grid.columns {
            let (x_mm, y_mm) = grid.cell_center(column, row);
            reference_points.push(synthesize_point(
                scenario,
                x_mm,
                y_mm,
                false,
                BASE_NOISE_RMS,
                8.0,
                0.02,
                &mut reference_rng,
            ));
        }
    }
    let reference = UsReference::from_points(
        format!("эталон {} (здоровая плита)", scenario.material.name),
        scenario.material.name,
        &reference_points,
        scenario.delay_ns,
    )?;
    let reference_velocity_mps = reference.velocity_mps;
    let nominal_modulus_gpa = dynamic_modulus_pa(
        reference.velocity_mps,
        scenario.material.density_kg_m3,
        scenario.material.poisson_ratio,
    ) / 1.0e9;

    // 2. Measured scan: every grid point becomes one ultrasonic shot.
    let mut shots = Vec::new();
    let mut sequence = 0u32;
    for row in 0..grid.rows {
        for column in 0..grid.columns {
            let (x_mm, y_mm) = grid.cell_center(column, row);
            let point = synthesize_point(
                scenario,
                x_mm,
                y_mm,
                true,
                scenario.noise_rms,
                scenario.tof_noise_ns,
                scenario.amplitude_noise,
                &mut rng,
            );
            shots.push((sequence, point.to_shot()));
            sequence += 1;
        }
    }
    if shots.is_empty() {
        return Err(UsSimError::EmptyScenario);
    }

    // 3. Real wire protocol + impaired link + decoder.
    let datagrams = transmit_shots(&shots, &scenario.network, &mut rng);
    let received = receive_shots(&datagrams);
    let mut scan = UsScan::new(
        scenario.columns,
        scenario.rows,
        scenario.length_mm,
        scenario.width_mm,
    );
    for (_, shot) in &received.shots {
        scan.place(UsPoint::from_shot(shot));
    }
    let lost_points = scan.total_cells().saturating_sub(scan.present_points());

    // 4. Production analysis and classification.
    let config = UsAnalysisConfig::with_delay_ns(scenario.delay_ns);
    let analysis = analyze_scan(&scan, &reference, &config)?;

    // 5. A-scan for one representative point.
    let (x_mm, y_mm) = scenario
        .defect
        .focus_point(scenario.length_mm / 2.0, scenario.width_mm / 2.0);
    let (ascan, _) = synthesize_ascan(
        scenario,
        &mut rng,
        format!(
            "({x_mm:.0}; {y_mm:.0}) мм — {}",
            scenario.defect.description()
        ),
    );

    let truth = UsGroundTruth {
        condition: scenario.expected.label().to_string(),
        description: scenario.defect.description(),
        notes: scenario.notes.clone(),
    };

    Ok(UsScenarioRun {
        scenario: scenario.clone(),
        seed,
        scan,
        reference,
        analysis,
        ascan,
        truth,
        datagrams: datagrams.len(),
        invalid_packets: received.invalid_packets,
        lost_points,
        reference_velocity_mps,
        nominal_modulus_gpa,
    })
}

fn summary_text(run: &UsScenarioRun) -> String {
    let assessment = &run.analysis.assessment;
    let mut out = String::new();
    out.push_str(&format!("scenario={}\n", run.scenario.id));
    out.push_str(&format!("title={}\n", run.scenario.title));
    out.push_str(&format!("seed={}\n", run.seed));
    out.push_str(&format!("expected={}\n", run.scenario.expected.label()));
    out.push_str(&format!("predicted={}\n", assessment.condition.label()));
    out.push_str(&format!(
        "anomaly_score={:.2}\nconfidence={:.3}\n",
        assessment.anomaly_score, assessment.confidence
    ));
    out.push_str(&format!(
        "reference_velocity_mps={:.2}\nmean_velocity_mps={:.2}\nmin_velocity_mps={:.2}\n",
        run.reference.velocity_mps, assessment.mean_velocity_mps, assessment.min_velocity_mps
    ));
    out.push_str(&format!(
        "reference_amplitude={:.5}\nmean_amplitude={:.5}\nmean_velocity_drop_pct={:.3}\nmean_amplitude_drop_db={:.3}\n",
        run.reference.amplitude,
        assessment.mean_amplitude,
        assessment.mean_velocity_drop_pct,
        assessment.mean_amplitude_drop_db
    ));
    out.push_str(&format!(
        "valid_points={}\nmissing_points={}\nlossless_lost_points={}\ndatagrams={}\ninvalid_packets={}\n",
        assessment.valid_points,
        assessment.missing_points,
        run.lost_points,
        run.datagrams,
        run.invalid_packets
    ));
    if let (Some(true_s), Some(picked_s)) = (run.ascan.true_arrival_s, run.ascan.picked_arrival_s) {
        out.push_str(&format!(
            "ascan_true_arrival_us={:.3}\nascan_picked_arrival_us={:.3}\n",
            true_s * 1e6,
            picked_s * 1e6
        ));
    }
    for flag in &assessment.flags {
        out.push_str(&format!("flag={flag}\n"));
    }
    out
}

/// Write a report bundle for one ultrasonic scenario.
pub fn write_bundle(run: &UsScenarioRun, directory: &Path) -> Result<UsBundle, UsSimError> {
    fs::create_dir_all(directory)?;
    let report_html = directory.join("report.html");
    let ascan_wav = directory.join("ascan.wav");
    let scan_csv = directory.join("scan.csv");
    let reference_path = directory.join("reference.txt");
    let summary_path = directory.join("summary.txt");

    let samples_f32: Vec<f32> = run
        .ascan
        .samples
        .iter()
        .map(|value| *value as f32)
        .collect();
    write_wav_f32(&ascan_wav, run.ascan.sample_rate_hz, &samples_f32)?;
    write_us_scan_csv(&scan_csv, &run.scan, &run.analysis)?;
    run.reference.save(&reference_path)?;
    fs::write(&summary_path, summary_text(run))?;

    let mut notes = run.scenario.notes.clone();
    notes.push(format!(
        "Цифровой двойник: seed {}. Пакетов передано {}, отклонено по CRC/формату {}, потеряно точек {}.",
        run.seed, run.datagrams, run.invalid_packets, run.lost_points
    ));
    notes.push(format!(
        "Номинальный модуль упругости по UPV: E_d ≈ {:.1} ГПа; эталонная скорость {:.0} м/с.",
        run.nominal_modulus_gpa, run.reference_velocity_mps
    ));
    if let (Some(true_s), Some(picked_s)) = (run.ascan.true_arrival_s, run.ascan.picked_arrival_s) {
        notes.push(format!(
            "A-скан: истинный приход {:.2} мкс, автодетектор {:.2} мкс (расхождение {:.2} мкс).",
            true_s * 1e6,
            picked_s * 1e6,
            (picked_s - true_s) * 1e6
        ));
    }
    let data = UsReportData {
        title: format!("Гранит — УЗ-контроль — {}", run.scenario.title),
        subtitle: run.scenario.description.clone(),
        generated_at: format_unix_utc(now_unix_s()),
        scenario: Some(run.scenario.id.clone()),
        notes,
        scan: run.scan.clone(),
        analysis: run.analysis.clone(),
        ground_truth: Some(run.truth.clone()),
        ascan: Some(run.ascan.clone()),
    };
    fs::write(&report_html, render_us_report_html(&data))?;

    Ok(UsBundle {
        directory: directory.to_path_buf(),
        report_html,
        ascan_wav,
        scan_csv,
        reference: reference_path,
        summary: summary_path,
    })
}

/// True when the predicted label satisfies the expected one.
pub fn is_match(expected: &str, predicted: &str) -> bool {
    expected.eq_ignore_ascii_case(predicted)
}

fn selected_scenarios(ids: &[String]) -> Result<Vec<UsScenario>, String> {
    let all = catalog();
    if ids.is_empty() {
        return Ok(all);
    }
    let mut selected = Vec::new();
    for id in ids {
        let scenario = all
            .iter()
            .find(|scenario| scenario.id == *id)
            .cloned()
            .ok_or_else(|| format!("unknown ultrasound scenario '{id}'"))?;
        selected.push(scenario);
    }
    Ok(selected)
}

/// Run all selected ultrasonic scenarios and write their bundles plus index.
pub fn run_suite(
    options: &UsSuiteOptions,
    mut on_run: impl FnMut(&UsScenarioRun, &UsBundle),
) -> Result<UsSuiteResult, String> {
    let scenarios = selected_scenarios(&options.scenario_ids)?;
    fs::create_dir_all(&options.output_dir).map_err(|error| error.to_string())?;
    let mut entries = Vec::new();
    let mut runs = Vec::new();
    let mut matched = 0usize;
    for scenario in &scenarios {
        let run = run_scenario(scenario, options.seed).map_err(|error| error.to_string())?;
        let directory = options.output_dir.join(&scenario.id);
        let bundle = write_bundle(&run, &directory).map_err(|error| error.to_string())?;
        let predicted = run.analysis.assessment.condition.label().to_string();
        let expected = scenario.expected.label().to_string();
        if is_match(&expected, &predicted) {
            matched += 1;
        }
        entries.push(UsSuiteEntry {
            title: scenario.title.clone(),
            scenario: scenario.id.clone(),
            expected,
            predicted,
            score: run.analysis.assessment.anomaly_score,
            mean_velocity_mps: run.analysis.assessment.mean_velocity_mps,
            valid_points: run.analysis.assessment.valid_points,
            missing_points: run.analysis.assessment.missing_points,
            report_path: format!("{}/report.html", scenario.id),
        });
        on_run(&run, &bundle);
        runs.push(run);
    }
    let index_path = options.output_dir.join("index.html");
    fs::write(
        &index_path,
        render_us_suite_html(
            "Гранит — УЗ-контроль — валидационный набор цифрового двойника",
            &entries,
            matched,
        ),
    )
    .map_err(|error| error.to_string())?;
    let lab_path = options.output_dir.join("us-lab.html");
    crate::us_visual::write_us_lab(&runs, &lab_path).map_err(|error| error.to_string())?;
    let lab3d_path = options.output_dir.join("us-lab3d.html");
    crate::us_visual3d::write_us_lab3d(&runs, &lab3d_path).map_err(|error| error.to_string())?;
    Ok(UsSuiteResult {
        entries,
        index_path,
        lab_path,
        lab3d_path,
        matched,
    })
}

/// Compact terminal table for a suite run.
pub fn format_table(entries: &[UsSuiteEntry]) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{:<18} {:<10} {:<10} {:>7} {:>9} {:>9}\n",
        "scenario", "expected", "predicted", "score", "V (m/s)", "points"
    ));
    out.push_str(&format!("{}\n", "-".repeat(70)));
    for entry in entries {
        out.push_str(&format!(
            "{:<18} {:<10} {:<10} {:>7.1} {:>9.0} {:>4}/{:<4}\n",
            entry.scenario,
            entry.expected,
            entry.predicted,
            entry.score,
            entry.mean_velocity_mps,
            entry.valid_points,
            entry.valid_points + entry.missing_points
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthy_scenario_is_healthy() {
        let scenario = find("healthy").unwrap();
        let run = run_scenario(&scenario, 1234).unwrap();
        assert_eq!(run.analysis.assessment.condition, Condition::Healthy);
        assert!(run.analysis.assessment.anomaly_score < 10.0);
        assert_eq!(run.analysis.assessment.missing_points, 0);
        // Velocity must match the material model.
        let velocity = material_velocity_mps(&GRANITE);
        assert!((run.reference.velocity_mps - velocity).abs() < 20.0);
        assert!((run.reference.velocity_mps - 4714.0).abs() < 20.0);
    }

    #[test]
    fn every_catalogue_scenario_matches_expected_label() {
        for scenario in catalog() {
            let run = run_scenario(&scenario, 0x5eed_1234).unwrap();
            let expected = scenario.expected.label();
            let predicted = run.analysis.assessment.condition.label();
            assert_eq!(
                expected, predicted,
                "scenario {}: expected {expected} got {predicted} (score {:.1}, flags {:?})",
                scenario.id, run.analysis.assessment.anomaly_score, run.analysis.assessment.flags
            );
        }
    }

    #[test]
    fn lossy_link_reports_missing_points() {
        let scenario = find("lossy-link").unwrap();
        let run = run_scenario(&scenario, 0x5eed_1234).unwrap();
        assert!(run.lost_points > 0, "expected some lost points");
        assert_eq!(run.analysis.assessment.condition, Condition::Healthy);
        assert!(run.analysis.assessment.missing_points > 0);
    }

    #[test]
    fn ascan_first_arrival_is_detected() {
        let scenario = find("healthy").unwrap();
        let run = run_scenario(&scenario, 1234).unwrap();
        let picked = run.ascan.picked_arrival_s.expect("arrival not picked");
        let true_s = run.ascan.true_arrival_s.unwrap();
        assert!(
            (picked - true_s).abs() < 15.0e-6,
            "picked {picked} vs true {true_s}"
        );
    }

    #[test]
    fn protocol_roundtrip_through_simulated_link() {
        let point = UsPoint {
            x_mm: 100.0,
            y_mm: 50.0,
            path_mm: 20.0,
            tof_ns: 4243.0,
            amplitude: 0.5,
            noise_rms: 0.004,
            gain_db: 66.0,
            temperature_c: 21.0,
            tx_freq_hz: 54_000.0,
            n_averages: 32,
            usable: true,
        };
        let shots = vec![(0u32, point.to_shot())];
        let mut rng = Rng::new(1);
        let datagrams = transmit_shots(&shots, &NetworkConfig::clean(), &mut rng);
        let received = receive_shots(&datagrams);
        assert_eq!(received.invalid_packets, 0);
        assert_eq!(received.shots.len(), 1);
        let decoded = UsPoint::from_shot(&received.shots[0].1);
        assert!((decoded.velocity_mps(0.0) - 4714.0).abs() < 5.0);
        assert!((decoded.amplitude - 0.5).abs() < 0.6);
    }
}
