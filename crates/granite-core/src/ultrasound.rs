//! Ultrasonic pulse-velocity (UPV) analysis for granite slabs.
//!
//! The instrument performs a **through-transmission** measurement: an
//! ultrasonic burst is launched into one face of the slab and the first
//! arrival is detected on the opposite face.  For a known path length `L`
//! the apparent longitudinal wave velocity is
//!
//! ```text
//! Vp = L / (t_tof - t_electronics)
//! ```
//!
//! and the amplitude of the received burst gives a second, complementary
//! indicator (attenuation / acoustic shadowing).  Cracks, voids and
//! delaminations increase the effective travel time and/or attenuate the
//! signal, so each scan point is compared with a healthy reference profile
//! measured on a pristine slab of the same geometry and support.
//!
//! Everything here is dependency-free and shared by the host and the
//! digital twin, exactly like the impact-modal pipeline in the other
//! modules.

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use granite_protocol::{us_flags, UltrasoundShot};

use crate::classify::Condition;
use crate::dsp::envelope::smooth_envelope;
use crate::time::now_unix_s;

/// Typical longitudinal wave velocity in unweathered granite, m/s.  Used as
/// a sanity-check range in documentation and tests; real measurements depend
/// on mineralogy (quartz-rich granites are faster).
pub const TYPICAL_GRANITE_VP_MPS: f64 = 5500.0;

/// Plausible velocity range for a solid stone slab, m/s.
pub const MIN_PLAUSIBLE_VELOCITY_MPS: f64 = 1500.0;
pub const MAX_PLAUSIBLE_VELOCITY_MPS: f64 = 7500.0;

/// Human-readable error returned by the UPV analysis functions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsError {
    EmptyScan,
    NoUsablePoints,
    ReferenceMissing,
    InvalidReference(String),
    InvalidScan(String),
}

impl fmt::Display for UsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScan => write!(f, "scan has no points"),
            Self::NoUsablePoints => write!(f, "no usable measurement points"),
            Self::ReferenceMissing => write!(f, "reference profile is not available"),
            Self::InvalidReference(message) => write!(f, "invalid reference: {message}"),
            Self::InvalidScan(message) => write!(f, "invalid scan: {message}"),
        }
    }
}

impl std::error::Error for UsError {}

/// One through-transmission measurement at a scan-grid position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UsPoint {
    pub x_mm: f64,
    pub y_mm: f64,
    /// Path length assumed by the instrument, millimetres (usually nominal
    /// slab thickness).
    pub path_mm: f64,
    /// Raw time of flight from pulse start to comparator capture, ns.
    pub tof_ns: f64,
    /// Peak receiver envelope amplitude, normalised to `[0, 1]`.
    pub amplitude: f64,
    /// RMS baseline noise of the receiver, normalised to `[0, 1]`.
    pub noise_rms: f64,
    /// Receiver gain, dB.
    pub gain_db: f64,
    /// Slab temperature, °C.
    pub temperature_c: f64,
    /// Excitation frequency, Hz.
    pub tx_freq_hz: f64,
    /// Number of pulses averaged by the device.
    pub n_averages: u16,
    /// False when the device flagged the point as unusable.
    pub usable: bool,
}

impl UsPoint {
    /// Apparent longitudinal velocity after removing the fixed electronics
    /// delay, m/s.
    pub fn velocity_mps(&self, delay_ns: f64) -> f64 {
        let travel_ns = (self.tof_ns - delay_ns).max(1.0);
        (self.path_mm * 1.0e-3) / (travel_ns * 1.0e-9)
    }

    /// Receiver signal-to-noise ratio, dB.
    pub fn snr_db(&self) -> f64 {
        let noise = self.noise_rms.max(1.0e-9);
        20.0 * (self.amplitude.max(1.0e-9) / noise).log10()
    }

    /// Convert a wire-protocol shot to an analysis point.
    pub fn from_shot(shot: &UltrasoundShot) -> Self {
        Self {
            x_mm: shot.x_mm as f64,
            y_mm: shot.y_mm as f64,
            path_mm: shot.path_mm as f64,
            tof_ns: shot.tof_ns as f64,
            amplitude: shot.amplitude as f64,
            noise_rms: shot.noise_rms as f64,
            gain_db: shot.gain_db as f64,
            temperature_c: shot.temperature_c as f64,
            tx_freq_hz: shot.tx_freq_hz as f64,
            n_averages: shot.n_averages,
            usable: shot.is_usable() && shot.flags & us_flags::SATURATED == 0,
        }
    }

    /// Convert back to a wire-protocol shot.
    pub fn to_shot(&self) -> UltrasoundShot {
        UltrasoundShot {
            tof_ns: self.tof_ns.max(0.0).round() as u64,
            amplitude: self.amplitude as f32,
            noise_rms: self.noise_rms as f32,
            gain_db: self.gain_db as f32,
            path_mm: self.path_mm as f32,
            x_mm: self.x_mm as f32,
            y_mm: self.y_mm as f32,
            temperature_c: self.temperature_c as f32,
            tx_freq_hz: self.tx_freq_hz.round() as u32,
            n_averages: self.n_averages,
            flags: if self.usable {
                us_flags::USABLE
            } else {
                us_flags::NO_ECHO
            },
            reserved: 0,
        }
    }
}

/// Time of flight for a path of `path_m` metres at `velocity_mps`, in ns.
pub fn time_of_flight_ns(path_m: f64, velocity_mps: f64) -> f64 {
    if velocity_mps <= 0.0 {
        return f64::INFINITY;
    }
    path_m / velocity_mps * 1.0e9
}

/// Longitudinal velocity from a known path and a travel time, m/s.
pub fn compute_velocity_mps(path_m: f64, time_s: f64) -> f64 {
    if time_s <= 0.0 {
        return 0.0;
    }
    path_m / time_s
}

/// Dynamic Young's modulus from the longitudinal velocity, Pa:
/// `E_d = rho * Vp^2 * (1 + nu) * (1 - 2 nu) / (1 - nu)`.
pub fn dynamic_modulus_pa(velocity_mps: f64, density_kg_m3: f64, poisson_ratio: f64) -> f64 {
    let nu = poisson_ratio;
    density_kg_m3 * velocity_mps * velocity_mps * (1.0 + nu) * (1.0 - 2.0 * nu) / (1.0 - nu)
}

/// Detect the first arrival in an A-scan waveform.
///
/// The envelope is computed with a Hilbert transform, the baseline level and
/// noise scale are estimated robustly (median and MAD over the whole trace,
/// which is valid when the burst occupies a minority of the record), and the
/// first crossing above `median + threshold_sigma * 1.4826 * MAD` is linearly
/// interpolated.  Returns the arrival time in seconds from the trace start.
pub fn pick_first_arrival(
    samples: &[f64],
    sample_rate_hz: f64,
    threshold_sigma: f64,
) -> Option<f64> {
    if samples.len() < 32 || sample_rate_hz <= 0.0 {
        return None;
    }
    let envelope = smooth_envelope(&crate::dsp::fft::hilbert_envelope(samples), 3);
    let median = median(&envelope);
    let mad = median_abs_dev(&envelope, median);
    let sigma = (1.4826 * mad).max(1.0e-9);
    let threshold = median + threshold_sigma.max(0.5) * sigma;
    for index in 1..envelope.len() {
        if envelope[index] > threshold && threshold > envelope[index - 1] {
            let span = (envelope[index] - envelope[index - 1]).max(1.0e-12);
            let fraction = ((threshold - envelope[index - 1]) / span).clamp(0.0, 1.0);
            let position = (index - 1) as f64 + fraction;
            return Some(position / sample_rate_hz);
        }
    }
    None
}

/// Healthy baseline profile for UPV classification.
#[derive(Clone, Debug, PartialEq)]
pub struct UsReference {
    pub name: String,
    pub material: String,
    pub nominal_path_mm: f64,
    pub velocity_mps: f64,
    pub velocity_spread_mps: f64,
    pub amplitude: f64,
    pub amplitude_spread: f64,
    pub tx_freq_hz: f64,
    pub created_unix_s: u64,
    pub points: usize,
}

impl UsReference {
    /// Build a robust (median/MAD) reference from a healthy scan.
    pub fn from_points(
        name: impl Into<String>,
        material: impl Into<String>,
        points: &[UsPoint],
        delay_ns: f64,
    ) -> Result<Self, UsError> {
        let usable: Vec<&UsPoint> = points
            .iter()
            .filter(|point| point.usable && point.path_mm > 0.0)
            .collect();
        if usable.is_empty() {
            return Err(UsError::NoUsablePoints);
        }
        let velocities: Vec<f64> = usable
            .iter()
            .map(|point| point.velocity_mps(delay_ns))
            .filter(|velocity| {
                velocity.is_finite()
                    && *velocity >= MIN_PLAUSIBLE_VELOCITY_MPS
                    && *velocity <= MAX_PLAUSIBLE_VELOCITY_MPS
            })
            .collect();
        if velocities.is_empty() {
            return Err(UsError::NoUsablePoints);
        }
        let amplitudes: Vec<f64> = usable.iter().map(|point| point.amplitude).collect();
        let velocity_mps = median(&velocities);
        let amplitude = median(&amplitudes);
        let velocity_spread_mps = (1.4826 * median_abs_dev(&velocities, velocity_mps)).max(1.0);
        let amplitude_spread = (1.4826 * median_abs_dev(&amplitudes, amplitude)).max(1.0e-4);
        let nominal_path_mm = median(&usable.iter().map(|point| point.path_mm).collect::<Vec<_>>());
        let tx_freq_hz = median(
            &usable
                .iter()
                .map(|point| point.tx_freq_hz)
                .collect::<Vec<_>>(),
        );
        Ok(Self {
            name: name.into(),
            material: material.into(),
            nominal_path_mm,
            velocity_mps,
            velocity_spread_mps,
            amplitude,
            amplitude_spread,
            tx_freq_hz,
            created_unix_s: now_unix_s(),
            points: usable.len(),
        })
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str("granite-us-reference 1\n");
        out.push_str(&format!("name={}\n", self.name.replace('\n', " ")));
        out.push_str(&format!("material={}\n", self.material.replace('\n', " ")));
        out.push_str(&format!("nominal_path_mm={:.6}\n", self.nominal_path_mm));
        out.push_str(&format!("velocity_mps={:.6}\n", self.velocity_mps));
        out.push_str(&format!(
            "velocity_spread_mps={:.6}\n",
            self.velocity_spread_mps
        ));
        out.push_str(&format!("amplitude={:.8}\n", self.amplitude));
        out.push_str(&format!("amplitude_spread={:.8}\n", self.amplitude_spread));
        out.push_str(&format!("tx_freq_hz={:.3}\n", self.tx_freq_hz));
        out.push_str(&format!("created_unix_s={}\n", self.created_unix_s));
        out.push_str(&format!("points={}\n", self.points));
        out
    }

    pub fn from_text(text: &str) -> Result<Self, UsError> {
        let mut lines = text.lines();
        let header = lines.next().unwrap_or("").trim();
        if header != "granite-us-reference 1" {
            return Err(UsError::InvalidReference(
                "not a granite-us-reference v1 profile".to_string(),
            ));
        }
        let mut reference = Self {
            name: "reference".to_string(),
            material: "granite".to_string(),
            nominal_path_mm: 20.0,
            velocity_mps: 0.0,
            velocity_spread_mps: 0.0,
            amplitude: 0.0,
            amplitude_spread: 0.0,
            tx_freq_hz: 54_000.0,
            created_unix_s: 0,
            points: 0,
        };
        let mut have_velocity = false;
        for (index, raw) in lines.enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line.split_once('=').ok_or_else(|| {
                UsError::InvalidReference(format!("line {}: missing '='", index + 2))
            })?;
            let number = |text: &str| -> Result<f64, UsError> {
                text.parse::<f64>().map_err(|_| {
                    UsError::InvalidReference(format!("line {}: bad number '{text}'", index + 2))
                })
            };
            match key {
                "name" => reference.name = value.to_string(),
                "material" => reference.material = value.to_string(),
                "nominal_path_mm" => reference.nominal_path_mm = number(value)?,
                "velocity_mps" => {
                    reference.velocity_mps = number(value)?;
                    have_velocity = true;
                }
                "velocity_spread_mps" => reference.velocity_spread_mps = number(value)?,
                "amplitude" => reference.amplitude = number(value)?,
                "amplitude_spread" => reference.amplitude_spread = number(value)?,
                "tx_freq_hz" => reference.tx_freq_hz = number(value)?,
                "created_unix_s" => {
                    reference.created_unix_s = value.parse().map_err(|_| {
                        UsError::InvalidReference(format!("line {}: bad timestamp", index + 2))
                    })?;
                }
                "points" => {
                    reference.points = value.parse().map_err(|_| {
                        UsError::InvalidReference(format!("line {}: bad point count", index + 2))
                    })?;
                }
                _ => {}
            }
        }
        if !have_velocity || reference.velocity_mps <= 0.0 || reference.amplitude <= 0.0 {
            return Err(UsError::InvalidReference(
                "velocity_mps and amplitude are required".to_string(),
            ));
        }
        Ok(reference)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        fs::write(path, self.to_text())
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let text = fs::read_to_string(path)?;
        Self::from_text(&text)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))
    }
}

/// Tunable parameters for UPV classification.  Defaults are deliberately
/// conservative: small velocity shifts (<1%) are ignored as measurement
/// noise, amplitude drop alone is treated as suspect coupling, and a combined
/// velocity + amplitude anomaly is required for a `DEFECT` verdict.
#[derive(Clone, Debug)]
pub struct UsClassifierConfig {
    pub velocity_tolerance_pct: f64,
    pub velocity_gain: f64,
    pub velocity_cap: f64,
    pub velocity_weight: f64,
    pub amplitude_tolerance_db: f64,
    pub amplitude_gain: f64,
    pub amplitude_cap: f64,
    pub amplitude_weight: f64,
    pub suspect_threshold: f64,
    pub defect_threshold: f64,
    /// Minimum receiver SNR for a point to be trusted, dB.
    pub min_snr_db: f64,
    /// Points with lower SNR are counted as missing / unusable.
    pub max_plausible_velocity_mps: f64,
}

impl Default for UsClassifierConfig {
    fn default() -> Self {
        Self {
            velocity_tolerance_pct: 1.0,
            velocity_gain: 6.0,
            velocity_cap: 65.0,
            velocity_weight: 0.9,
            amplitude_tolerance_db: 1.5,
            amplitude_gain: 2.5,
            amplitude_cap: 70.0,
            amplitude_weight: 0.7,
            suspect_threshold: 30.0,
            defect_threshold: 55.0,
            min_snr_db: 6.0,
            max_plausible_velocity_mps: MAX_PLAUSIBLE_VELOCITY_MPS,
        }
    }
}

/// Analysis configuration shared by host and twin.
#[derive(Clone, Debug)]
pub struct UsAnalysisConfig {
    /// Fixed electronics delay to subtract from every TOF, ns.
    pub delay_ns: f64,
    pub classifier: UsClassifierConfig,
}

impl Default for UsAnalysisConfig {
    fn default() -> Self {
        Self {
            delay_ns: 0.0,
            classifier: UsClassifierConfig::default(),
        }
    }
}

impl UsAnalysisConfig {
    pub fn with_delay_ns(delay_ns: f64) -> Self {
        Self {
            delay_ns,
            ..Self::default()
        }
    }
}

/// Per-point assessment relative to a healthy reference.
#[derive(Clone, Debug)]
pub struct UsPointAssessment {
    pub condition: Condition,
    pub score: f64,
    pub velocity_mps: f64,
    pub velocity_drop_pct: f64,
    /// Positive when the point is weaker than the reference, in dB.
    pub amplitude_drop_db: f64,
    pub flags: Vec<String>,
}

/// Scan-wide assessment.
#[derive(Clone, Debug)]
pub struct UsAssessment {
    pub condition: Condition,
    pub anomaly_score: f64,
    pub confidence: f64,
    pub flags: Vec<String>,
    pub worst_point: Option<(usize, usize)>,
    pub mean_velocity_mps: f64,
    pub min_velocity_mps: f64,
    pub mean_amplitude: f64,
    pub mean_velocity_drop_pct: f64,
    pub mean_amplitude_drop_db: f64,
    pub max_amplitude_drop_db: f64,
    pub valid_points: usize,
    pub missing_points: usize,
}

/// Result of analysing a full scan against a reference.
#[derive(Clone, Debug)]
pub struct UsScanAnalysis {
    pub columns: usize,
    pub rows: usize,
    pub reference: UsReference,
    pub points: Vec<Option<UsPointAssessment>>,
    pub assessment: UsAssessment,
}

impl UsScanAnalysis {
    pub fn point(&self, column: usize, row: usize) -> Option<&UsPointAssessment> {
        if column >= self.columns || row >= self.rows {
            return None;
        }
        self.points
            .get(row * self.columns + column)
            .and_then(|entry| entry.as_ref())
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, usize, &UsPointAssessment)> {
        self.points
            .iter()
            .enumerate()
            .filter_map(move |(index, entry)| {
                entry
                    .as_ref()
                    .map(|point| (index % self.columns, index / self.columns, point))
            })
    }
}

/// A rectangular C-scan grid.  `points` is row-major with `rows` rows of
/// `columns` cells; `None` marks a missing shot (lost packet, no echo).
#[derive(Clone, Debug)]
pub struct UsScan {
    pub columns: usize,
    pub rows: usize,
    pub length_mm: f64,
    pub width_mm: f64,
    pub points: Vec<Option<UsPoint>>,
}

impl UsScan {
    pub fn new(columns: usize, rows: usize, length_mm: f64, width_mm: f64) -> Self {
        let mut points = Vec::with_capacity(columns * rows);
        points.resize(columns * rows, None);
        Self {
            columns,
            rows,
            length_mm,
            width_mm,
            points,
        }
    }

    /// Centre coordinates of a grid cell in millimetres.
    pub fn cell_center(&self, column: usize, row: usize) -> (f64, f64) {
        let columns = self.columns.max(1) as f64;
        let rows = self.rows.max(1) as f64;
        (
            (column as f64 + 0.5) * self.length_mm / columns,
            (row as f64 + 0.5) * self.width_mm / rows,
        )
    }

    /// Nearest cell for a coordinate pair, clamped to the grid.
    pub fn nearest_cell(&self, x_mm: f64, y_mm: f64) -> (usize, usize) {
        let columns = self.columns.max(1);
        let rows = self.rows.max(1);
        let column = ((x_mm / self.length_mm.max(1.0e-9)) * columns as f64).floor() as isize;
        let row = ((y_mm / self.width_mm.max(1.0e-9)) * rows as f64).floor() as isize;
        (
            column.clamp(0, columns as isize - 1) as usize,
            row.clamp(0, rows as isize - 1) as usize,
        )
    }

    /// Place a point into its nearest cell.
    pub fn place(&mut self, point: UsPoint) {
        if self.columns == 0 || self.rows == 0 {
            return;
        }
        let (column, row) = self.nearest_cell(point.x_mm, point.y_mm);
        self.points[row * self.columns + column] = Some(point);
    }

    /// Build a scan from a list of measured points.
    pub fn from_points(
        columns: usize,
        rows: usize,
        length_mm: f64,
        width_mm: f64,
        points: impl IntoIterator<Item = UsPoint>,
    ) -> Result<Self, UsError> {
        if columns == 0 || rows == 0 || length_mm <= 0.0 || width_mm <= 0.0 {
            return Err(UsError::InvalidScan(
                "grid dimensions must be positive".to_string(),
            ));
        }
        let mut scan = Self::new(columns, rows, length_mm, width_mm);
        for point in points {
            scan.place(point);
        }
        Ok(scan)
    }

    pub fn point(&self, column: usize, row: usize) -> Option<&UsPoint> {
        if column >= self.columns || row >= self.rows {
            return None;
        }
        self.points
            .get(row * self.columns + column)
            .and_then(|entry| entry.as_ref())
    }

    pub fn total_cells(&self) -> usize {
        self.columns * self.rows
    }

    pub fn present_points(&self) -> usize {
        self.points.iter().filter(|entry| entry.is_some()).count()
    }

    pub fn iter_points(&self) -> impl Iterator<Item = (usize, usize, &UsPoint)> {
        self.points
            .iter()
            .enumerate()
            .filter_map(move |(index, entry)| {
                entry
                    .as_ref()
                    .map(|point| (index % self.columns, index / self.columns, point))
            })
    }
}

/// Assess one point against a healthy reference.
pub fn assess_point(
    point: &UsPoint,
    reference: &UsReference,
    config: &UsAnalysisConfig,
) -> Option<UsPointAssessment> {
    if !point.usable || point.path_mm <= 0.0 || point.amplitude <= 0.0 {
        return None;
    }
    if point.snr_db() < config.classifier.min_snr_db {
        return None;
    }
    let velocity_mps = point.velocity_mps(config.delay_ns);
    if !velocity_mps.is_finite()
        || velocity_mps < MIN_PLAUSIBLE_VELOCITY_MPS
        || velocity_mps > config.classifier.max_plausible_velocity_mps
    {
        return None;
    }
    let classifier = &config.classifier;
    let velocity_drop_pct =
        (reference.velocity_mps - velocity_mps) / reference.velocity_mps * 100.0;
    let amplitude_drop_db =
        20.0 * (reference.amplitude.max(1.0e-9) / point.amplitude.max(1.0e-9)).log10();
    let velocity_term = ((velocity_drop_pct - classifier.velocity_tolerance_pct).max(0.0)
        * classifier.velocity_gain)
        .min(classifier.velocity_cap);
    let amplitude_term = ((amplitude_drop_db - classifier.amplitude_tolerance_db).max(0.0)
        * classifier.amplitude_gain)
        .min(classifier.amplitude_cap);
    let score = (classifier.velocity_weight * velocity_term
        + classifier.amplitude_weight * amplitude_term)
        .clamp(0.0, 100.0);
    let condition = if score >= classifier.defect_threshold {
        Condition::Defect
    } else if score >= classifier.suspect_threshold {
        Condition::Suspect
    } else {
        Condition::Healthy
    };
    let mut flags = Vec::new();
    if velocity_drop_pct > classifier.velocity_tolerance_pct * 2.0 {
        flags.push(format!(
            "скорость ниже эталона на {:.1}%",
            velocity_drop_pct
        ));
    } else if velocity_drop_pct < -classifier.velocity_tolerance_pct * 2.0 {
        flags.push(format!(
            "скорость выше эталона на {:.1}%",
            -velocity_drop_pct
        ));
    }
    if amplitude_drop_db > classifier.amplitude_tolerance_db * 2.5 {
        flags.push(format!(
            "амплитуда ниже эталона на {:.1} дБ",
            amplitude_drop_db
        ));
    }
    Some(UsPointAssessment {
        condition,
        score,
        velocity_mps,
        velocity_drop_pct,
        amplitude_drop_db,
        flags,
    })
}

/// Analyse a whole C-scan against a reference profile.
pub fn analyze_scan(
    scan: &UsScan,
    reference: &UsReference,
    config: &UsAnalysisConfig,
) -> Result<UsScanAnalysis, UsError> {
    if scan.columns == 0 || scan.rows == 0 {
        return Err(UsError::EmptyScan);
    }
    let total = scan.total_cells();
    let mut points: Vec<Option<UsPointAssessment>> = Vec::with_capacity(total);
    let mut scored: Vec<(f64, usize, usize)> = Vec::new();
    let mut velocities = Vec::new();
    let mut amplitudes = Vec::new();
    let mut velocity_drops = Vec::new();
    let mut amplitude_drops = Vec::new();

    for row in 0..scan.rows {
        for column in 0..scan.columns {
            let assessment = scan
                .point(column, row)
                .and_then(|point| assess_point(point, reference, config));
            if let Some(point) = scan.point(column, row) {
                if let Some(entry) = &assessment {
                    velocities.push(entry.velocity_mps);
                    amplitudes.push(point.amplitude);
                    velocity_drops.push(entry.velocity_drop_pct);
                    amplitude_drops.push(entry.amplitude_drop_db);
                }
            }
            if let Some(entry) = &assessment {
                scored.push((entry.score, column, row));
            }
            points.push(assessment);
        }
    }

    if scored.is_empty() {
        return Err(UsError::NoUsablePoints);
    }
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let worst = scored[0];
    let top_n = scored.len().min(3);
    let top_mean = scored.iter().take(top_n).map(|entry| entry.0).sum::<f64>() / top_n as f64;
    let max_score = worst.0;
    // A defect normally affects several adjacent points, while a single
    // glitchy point should not dominate the verdict.  The weighted blend
    // keeps a strong local indication visible without trusting it blindly.
    let scan_score = (0.75 * max_score + 0.25 * top_mean).clamp(0.0, 100.0);
    let classifier = &config.classifier;
    let condition = if scan_score >= classifier.defect_threshold {
        Condition::Defect
    } else if scan_score >= classifier.suspect_threshold {
        Condition::Suspect
    } else {
        Condition::Healthy
    };
    let margin = match condition {
        Condition::Healthy => classifier.suspect_threshold - scan_score,
        Condition::Suspect => (scan_score - classifier.suspect_threshold)
            .min(classifier.defect_threshold - scan_score),
        Condition::Defect => scan_score - classifier.defect_threshold,
        Condition::Unknown => 0.0,
    };
    let confidence = (0.55 + margin.abs() / 60.0).clamp(0.55, 0.99);

    let mean_velocity_mps = mean(&velocities);
    let min_velocity_mps = velocities.iter().cloned().fold(f64::INFINITY, f64::min);
    let mean_amplitude = mean(&amplitudes);
    let mean_velocity_drop_pct = mean(&velocity_drops);
    let mean_amplitude_drop_db = mean(&amplitude_drops);
    let max_amplitude_drop_db = amplitude_drops.iter().cloned().fold(0.0_f64, f64::max);
    let valid_points = scored.len();
    let missing_points = total.saturating_sub(valid_points);

    let mut flags = Vec::new();
    let worst_point = Some((worst.1, worst.2));
    if let Some(point) = scan.point(worst.1, worst.2).and_then(|point| {
        assess_point(point, reference, config).map(|assessment| (point, assessment))
    }) {
        let (worst_scan_point, worst_assessment) = point;
        if condition != Condition::Healthy {
            flags.push(format!(
                "Аномалия в точке ({:.1}; {:.1}) мм: скорость {:.0} м/с ({:+.1}%), амплитуда {:+.1} дБ, балл {:.1}",
                worst_scan_point.x_mm,
                worst_scan_point.y_mm,
                worst_assessment.velocity_mps,
                -worst_assessment.velocity_drop_pct,
                -worst_assessment.amplitude_drop_db,
                worst_assessment.score
            ));
        }
    }
    if condition != Condition::Healthy {
        let anomalies = scored
            .iter()
            .filter(|entry| entry.0 >= classifier.suspect_threshold)
            .count();
        flags.push(format!(
            "Аномальных точек: {} из {} (порог {:.0} баллов)",
            anomalies, valid_points, classifier.suspect_threshold
        ));
    }
    if mean_velocity_drop_pct.abs() < 2.0 && mean_amplitude_drop_db > 3.0 {
        flags.push(format!(
            "Средняя амплитуда снижена на {:.1} дБ при нормальной скорости — проверьте акустический контакт (гель и прижим)",
            mean_amplitude_drop_db
        ));
    }
    if mean_velocity_drop_pct > 2.0 {
        flags.push(format!(
            "Средняя скорость ниже эталонной на {:.1}%",
            mean_velocity_drop_pct
        ));
    }
    if missing_points > 0 {
        flags.push(format!(
            "Нет достоверных данных в {} из {} точек сканирования",
            missing_points, total
        ));
    }

    Ok(UsScanAnalysis {
        columns: scan.columns,
        rows: scan.rows,
        reference: reference.clone(),
        points,
        assessment: UsAssessment {
            condition,
            anomaly_score: scan_score,
            confidence,
            flags,
            worst_point,
            mean_velocity_mps,
            min_velocity_mps,
            mean_amplitude,
            mean_velocity_drop_pct,
            mean_amplitude_drop_db,
            max_amplitude_drop_db,
            valid_points,
            missing_points,
        },
    })
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 0 {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    }
}

fn median_abs_dev(values: &[f64], center: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let deviations: Vec<f64> = values.iter().map(|value| (value - center).abs()).collect();
    median(&deviations)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy_point(x_mm: f64, y_mm: f64) -> UsPoint {
        // 20 mm path, 4714 m/s -> 4243 ns plus 120 ns electronics delay.
        UsPoint {
            x_mm,
            y_mm,
            path_mm: 20.0,
            tof_ns: 4243.0,
            amplitude: 0.55,
            noise_rms: 0.004,
            gain_db: 66.0,
            temperature_c: 21.0,
            tx_freq_hz: 54_000.0,
            n_averages: 32,
            usable: true,
        }
    }

    #[test]
    fn velocity_math_roundtrip() {
        let point = healthy_point(0.0, 0.0);
        let velocity = point.velocity_mps(0.0);
        assert!((velocity - 4714.0).abs() < 5.0, "velocity {velocity}");
        let tof = time_of_flight_ns(0.020, 4714.0);
        assert!((tof - 4242.68).abs() < 1.0, "tof {tof}");
        let modulus_pa = dynamic_modulus_pa(4714.0, 2700.0, 0.25);
        assert!((modulus_pa / 1.0e9 - 50.0).abs() < 0.5);
    }

    #[test]
    fn first_arrival_finds_burst() {
        let fs = 2_000_000.0;
        let n = 4096;
        let true_arrival_s = 40.0e-6;
        let frequency = 54_000.0;
        let mut samples = vec![0.0; n];
        let mut state = 0x1234_5678u64;
        let mut next_normal = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let u1 = ((state >> 11) as f64 / (1u64 << 53) as f64).max(1e-12);
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let u2 = (state >> 11) as f64 / (1u64 << 53) as f64;
            (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
        };
        for sample in samples.iter_mut() {
            *sample = 0.005 * next_normal();
        }
        let start = (true_arrival_s * fs) as usize;
        for (index, sample) in samples
            .iter_mut()
            .enumerate()
            .take((start + 600).min(n))
            .skip(start)
        {
            let t = (index - start) as f64 / fs;
            let envelope = (-(t - 15.0e-6).powi(2) / (2.0 * 8.0e-6_f64.powi(2))).exp();
            *sample += 0.6 * envelope * (2.0 * std::f64::consts::PI * frequency * t).sin();
        }
        let picked = pick_first_arrival(&samples, fs, 6.0).expect("arrival not found");
        assert!(
            (picked - true_arrival_s).abs() < 8.0e-6,
            "picked {picked} vs {true_arrival_s}"
        );
    }

    #[test]
    fn reference_roundtrip_and_classification() {
        let points: Vec<UsPoint> = (0..9)
            .map(|index| healthy_point(index as f64 * 50.0, 0.0))
            .collect();
        let reference = UsReference::from_points("test", "granite", &points, 0.0).unwrap();
        assert!((reference.velocity_mps - 4714.0).abs() < 5.0);
        let restored = UsReference::from_text(&reference.to_text()).unwrap();
        assert!((restored.velocity_mps - reference.velocity_mps).abs() < 1e-6);

        let config = UsAnalysisConfig::default();
        let mut scan = UsScan::new(3, 3, 300.0, 300.0);
        for point in &points {
            scan.place(*point);
        }
        let analysis = analyze_scan(&scan, &reference, &config).unwrap();
        assert_eq!(analysis.assessment.condition, Condition::Healthy);
        assert!(analysis.assessment.anomaly_score < 5.0);

        // Velocity drop of 15% + 13 dB attenuation -> defect.
        let mut damaged = healthy_point(100.0, 100.0);
        damaged.tof_ns = time_of_flight_ns(0.020, 4714.0 * 0.85);
        damaged.amplitude = 0.55 * 10.0_f64.powf(-13.0 / 20.0);
        scan.place(damaged);
        let analysis = analyze_scan(&scan, &reference, &config).unwrap();
        assert_eq!(analysis.assessment.condition, Condition::Defect);

        // Amplitude-only loss -> suspect (coupling warning, not a defect).
        let mut scan = UsScan::new(3, 3, 300.0, 300.0);
        for point in &points {
            scan.place(*point);
        }
        for column in 0..3 {
            let (x, y) = scan.cell_center(column, 1);
            let mut point = healthy_point(x, y);
            point.amplitude *= 10.0_f64.powf(-20.0 / 20.0);
            scan.place(point);
        }
        let analysis = analyze_scan(&scan, &reference, &config).unwrap();
        assert_eq!(analysis.assessment.condition, Condition::Suspect);
        assert!(analysis
            .assessment
            .flags
            .iter()
            .any(|flag| flag.contains("контакт")));
    }

    #[test]
    fn missing_points_are_reported() {
        let mut scan = UsScan::new(3, 3, 300.0, 300.0);
        for (column, row) in [(0usize, 0usize), (1, 0), (2, 0), (0, 1)] {
            let (x, y) = scan.cell_center(column, row);
            scan.place(healthy_point(x, y));
        }
        let points: Vec<UsPoint> = scan.iter_points().map(|(_, _, point)| *point).collect();
        let reference = UsReference::from_points("test", "granite", &points, 0.0).unwrap();
        let analysis = analyze_scan(&scan, &reference, &UsAnalysisConfig::default()).unwrap();
        assert_eq!(analysis.assessment.valid_points, 4);
        assert_eq!(analysis.assessment.missing_points, 5);
    }
}
