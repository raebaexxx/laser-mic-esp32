//! Ultrasonic through-transmission mode (skeleton for hardware bring-up).
//!
//! Wiring for ESP32 classic:
//!
//! | ESP32 pin | Signal | Connects to |
//! |-----------|--------|-------------|
//! | GPIO25 | TX burst | push-pull MOSFET / TC4427 driver -> 54 kHz transducer |
//! | GPIO34 | comparator input | LM311 / TLV3501 output (open-collector, pull-up to 3V3) |
//!
//! The firmware generates a short tone burst on GPIO25 by toggling the pin
//! with 80 MHz GPTimer timing, polls the comparator input and records the
//! elapsed time to the first edge.  Shots are averaged (median TOF) and
//! encoded with the real `granite-protocol` `Ultrasound` packet.
//!
//! Limitations of this bring-up skeleton:
//! - the receiver peak amplitude is not measured yet (placeholder 0.5); the
//!   analog peak detector / ADC channel is the next hardware step;
//! - the grid coordinates are compile-time constants (`GRANITE_US_X_MM`,
//!   `GRANITE_US_Y_MM`, `GRANITE_US_PATH_MM`); an automated scanner or a
//!   button-triggered host command will supply real coordinates later;
//! - polling introduces a small jitter; the production version should use
//!   MCPWM/GPTimer input capture or a comparator interrupt.
//!
//! It has not been flashed or validated on hardware yet.

use std::net::UdpSocket;

use anyhow::Result;
use esp_idf_svc::hal::delay::FreeRtos;
use esp_idf_svc::hal::gpio::{Input, InputPin, Output, OutputPin, PinDriver, Pull};
use esp_idf_svc::hal::timer::{TimerConfig as GptTimerConfig, TimerDriver};
use esp_idf_svc::hal::units::Hertz;
use granite_protocol::{
    encode_ultrasound, us_flags, PacketHeader, UltrasoundShot, HEADER_LEN,
    ULTRASOUND_PAYLOAD_LEN,
};
use log::{info, warn};

const TX_FREQ_HZ: u32 = 54_000;
const PULSE_CYCLES: u32 = 3;
const TIMER_RESOLUTION_HZ: u32 = 80_000_000;
const SHOT_AVERAGES: usize = 16;
const LISTEN_TIMEOUT_NS: u64 = 500_000;
const SHOT_INTERVAL_MS: u32 = 200;
const DEVICE_ID: u32 = 0x4752_4e54;

fn env_f32(value: Option<&str>, default: f32) -> f32 {
    value.and_then(|text| text.parse().ok()).unwrap_or(default)
}

fn median_u64(values: &mut [u64]) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    Some(values[values.len() / 2])
}

/// Record one shot (ticks at `TIMER_RESOLUTION_HZ`) or `None` on timeout.
fn single_shot<'d>(
    tx: &mut PinDriver<'d, Output>,
    comparator: &PinDriver<'d, Input>,
    timer: &TimerDriver<'d>,
) -> Option<u64> {
    // Wait for the comparator to return to idle-low before firing.
    let start_wait = timer.get_raw_count().ok()?;
    while comparator.is_high() {
        let now = timer.get_raw_count().ok()?;
        if now.wrapping_sub(start_wait) > 2_000 {
            // Still high after 25 us: treat as a stuck/blocked receiver.
            return None;
        }
    }
    let period_ticks = (TIMER_RESOLUTION_HZ as u64) / (TX_FREQ_HZ as u64);
    let half_period = (period_ticks / 2).max(1);
    let burst_ticks = period_ticks * PULSE_CYCLES as u64;
    let timeout_ticks = (TIMER_RESOLUTION_HZ as u64) * LISTEN_TIMEOUT_NS / 1_000_000_000;

    let t0 = timer.get_raw_count().ok()?;
    if tx.set_high().is_err() {
        return None;
    }
    let mut next_edge = half_period;
    let mut high = true;
    loop {
        let now = timer.get_raw_count().ok()?;
        let elapsed = now.wrapping_sub(t0);
        if comparator.is_high() {
            let _ = tx.set_low();
            return Some(elapsed);
        }
        if elapsed >= timeout_ticks {
            let _ = tx.set_low();
            return None;
        }
        if elapsed < burst_ticks {
            if elapsed >= next_edge {
                high = !high;
                let result = if high { tx.set_high() } else { tx.set_low() };
                if result.is_err() {
                    return None;
                }
                next_edge += half_period;
            }
        } else if high {
            let _ = tx.set_low();
            high = false;
        }
    }
}

/// Run the ultrasonic measurement loop and stream shots to the host.
pub fn run<'d, TX, RX>(
    socket: &UdpSocket,
    tx_pin: TX,
    comparator_pin: RX,
) -> Result<()>
where
    TX: OutputPin + 'd,
    RX: InputPin + 'd,
{
    let mut tx = PinDriver::output(tx_pin)?;
    let comparator = PinDriver::input(comparator_pin, Pull::Down)?;
    let mut timer: TimerDriver<'static> = TimerDriver::new(&GptTimerConfig {
        resolution: Hertz(TIMER_RESOLUTION_HZ),
        ..Default::default()
    })?;
    timer.enable()?;
    timer.start()?;

    let path_mm = env_f32(option_env!("GRANITE_US_PATH_MM"), 20.0);
    let x_mm = env_f32(option_env!("GRANITE_US_X_MM"), 300.0);
    let y_mm = env_f32(option_env!("GRANITE_US_Y_MM"), 200.0);
    info!(
        "ultrasound mode: {TX_FREQ_HZ} Hz, {PULSE_CYCLES} cycles, path {path_mm:.1} mm at ({x_mm:.1}; {y_mm:.1})"
    );
    info!("note: amplitude channel is a placeholder; TOF is measured by comparator polling");

    let mut buffer = vec![0u8; HEADER_LEN + ULTRASOUND_PAYLOAD_LEN + 16];
    let mut sequence = 0u32;
    loop {
        let mut tofs = Vec::with_capacity(SHOT_AVERAGES);
        for _ in 0..SHOT_AVERAGES {
            if let Some(ticks) = single_shot(&mut tx, &comparator, &timer) {
                let tof_ns = ticks * 1_000_000_000 / TIMER_RESOLUTION_HZ as u64;
                tofs.push(tof_ns);
            }
            FreeRtos::delay_ms(2);
        }
        if tofs.len() * 2 < SHOT_AVERAGES {
            warn!(
                "ultrasound: only {}/{} shots valid (no echo / bad coupling)",
                tofs.len(),
                SHOT_AVERAGES
            );
            FreeRtos::delay_ms(SHOT_INTERVAL_MS);
            continue;
        }
        let Some(tof_ns) = median_u64(&mut tofs) else {
            continue;
        };
        let shot = UltrasoundShot {
            tof_ns,
            amplitude: 0.5,
            noise_rms: 0.004,
            gain_db: 66.0,
            path_mm,
            x_mm,
            y_mm,
            temperature_c: 21.5,
            tx_freq_hz: TX_FREQ_HZ,
            n_averages: tofs.len() as u16,
            flags: us_flags::USABLE,
            reserved: 0,
        };
        let timestamp_ns = sequence as u64 * SHOT_INTERVAL_MS as u64 * 1_000_000;
        let header = PacketHeader::ultrasound(sequence, DEVICE_ID, timestamp_ns);
        match encode_ultrasound(&header, &shot, &mut buffer) {
            Ok(written) => match socket.send(&buffer[..written]) {
                Ok(count) if count == written => {
                    info!(
                        "shot {sequence}: tof {tof_ns} ns, {} valid averages",
                        tofs.len()
                    );
                }
                Ok(count) => warn!("short UDP send: {count}/{written}"),
                Err(error) => warn!("UDP send failed: {error}"),
            },
            Err(error) => warn!("encode failed: {error}"),
        }
        sequence = sequence.wrapping_add(1);
        FreeRtos::delay_ms(SHOT_INTERVAL_MS);
    }
}
