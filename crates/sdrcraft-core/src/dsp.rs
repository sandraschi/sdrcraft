//! Multi-mode pure-Rust DSP demodulators, squelch, AGC, and live PCM tap.
//!
//! Zero unsafe code, zero panics. Supports WFM (with de-emphasis), NFM, AM
//! (with DC-blocking), USB, LSB, and CW (with BFO), plus block RMS squelch,
//! envelope-tracking AGC, and a bounded live PCM ring buffer for off-air
//! symbol decoders.

use crate::error::DeviceError;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::f64::consts::TAU;
use std::sync::{Mutex, OnceLock};

/// Supported audio demodulation modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemodMode {
    Wfm,
    Nfm,
    Am,
    Usb,
    Lsb,
    Cw,
}

impl DemodMode {
    pub fn parse(raw: &str) -> Result<Self, DeviceError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "fm" | "wfm" => Ok(Self::Wfm),
            "nfm" => Ok(Self::Nfm),
            "am" => Ok(Self::Am),
            "usb" => Ok(Self::Usb),
            "lsb" => Ok(Self::Lsb),
            "cw" => Ok(Self::Cw),
            other => Err(DeviceError::InvalidInput(format!(
                "Unsupported audio mode '{other}'. Supported: wfm, nfm, am, usb, lsb, cw"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wfm => "wfm",
            Self::Nfm => "nfm",
            Self::Am => "am",
            Self::Usb => "usb",
            Self::Lsb => "lsb",
            Self::Cw => "cw",
        }
    }

    pub fn default_passband_khz(self) -> f64 {
        match self {
            Self::Wfm => 150.0,
            Self::Nfm => 12.5,
            Self::Am => 10.0,
            Self::Usb | Self::Lsb => 2.7,
            Self::Cw => 0.5,
        }
    }
}

/// Automatic Gain Control speed profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgcSpeed {
    Off,
    Fast,
    Medium,
    Slow,
}

impl AgcSpeed {
    pub fn parse(raw: &str) -> Result<Self, DeviceError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" | "manual" | "none" => Ok(Self::Off),
            "fast" => Ok(Self::Fast),
            "medium" | "med" => Ok(Self::Medium),
            "slow" => Ok(Self::Slow),
            other => Err(DeviceError::InvalidInput(format!(
                "Unsupported AGC mode '{other}'. Supported: off, fast, medium, slow"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Fast => "fast",
            Self::Medium => "medium",
            Self::Slow => "slow",
        }
    }

    fn attack_release(self) -> (f32, f32) {
        match self {
            Self::Off => (0.0, 0.0),
            Self::Fast => (0.08, 0.004),
            Self::Medium => (0.03, 0.0012),
            Self::Slow => (0.01, 0.0003),
        }
    }
}

/// Runtime DSP settings shared between the UI, MCP commands, and audio relay.
#[derive(Debug, Clone, Copy)]
pub struct DspConfig {
    pub mode: DemodMode,
    /// Squelch threshold in dBFS (-120.0 = effectively open).
    pub squelch_db: f32,
    pub agc: AgcSpeed,
    /// WFM de-emphasis time constant in microseconds (50 EU, 75 US).
    pub deemphasis_us: f32,
    /// CW BFO beat pitch in Hz.
    pub cw_bfo_hz: f64,
    /// Software output volume multiplier (`0.0..=2.0`, default `1.0`).
    pub volume: f32,
    /// Mute audio output when `true`.
    pub muted: bool,
}

impl Default for DspConfig {
    fn default() -> Self {
        Self {
            mode: DemodMode::Wfm,
            squelch_db: -120.0,
            agc: AgcSpeed::Medium,
            deemphasis_us: 50.0,
            cw_bfo_hz: 700.0,
            volume: 1.0,
            muted: false,
        }
    }
}

impl DspConfig {
    pub fn to_json(self) -> Value {
        json!({
            "mode": self.mode.as_str(),
            "passband_khz": self.mode.default_passband_khz(),
            "squelch_db": self.squelch_db,
            "agc": self.agc.as_str(),
            "deemphasis_us": self.deemphasis_us,
            "cw_bfo_hz": self.cw_bfo_hz,
            "volume": self.volume,
            "muted": self.muted,
        })
    }
}

static DSP_CONFIG: OnceLock<Mutex<DspConfig>> = OnceLock::new();

pub fn current_config() -> DspConfig {
    DSP_CONFIG
        .get_or_init(|| Mutex::new(DspConfig::default()))
        .lock()
        .map(|g| *g)
        .unwrap_or_default()
}

pub fn update_config(
    mode: Option<&str>,
    squelch_db: Option<f32>,
    agc: Option<&str>,
) -> Result<DspConfig, DeviceError> {
    let parsed_mode = match mode {
        Some(m) => Some(DemodMode::parse(m)?),
        None => None,
    };
    let parsed_agc = match agc {
        Some(a) => Some(AgcSpeed::parse(a)?),
        None => None,
    };
    let mut guard = DSP_CONFIG
        .get_or_init(|| Mutex::new(DspConfig::default()))
        .lock()
        .map_err(|_| DeviceError::Protocol("dsp config lock poisoned".to_string()))?;
    if let Some(m) = parsed_mode {
        guard.mode = m;
    }
    if let Some(sq) = squelch_db {
        if !sq.is_finite() {
            return Err(DeviceError::InvalidInput(
                "squelch_db must be finite".to_string(),
            ));
        }
        guard.squelch_db = sq.clamp(-120.0, 0.0);
    }
    if let Some(a) = parsed_agc {
        guard.agc = a;
    }
    Ok(*guard)
}

/// Update software volume (`0.0..=2.0`) and/or mute state directly.
pub fn set_audio_gain(volume: Option<f32>, muted: Option<bool>) -> DspConfig {
    if let Ok(mut guard) = DSP_CONFIG
        .get_or_init(|| Mutex::new(DspConfig::default()))
        .lock()
    {
        if let Some(v) = volume {
            if v.is_finite() {
                guard.volume = v.clamp(0.0, 2.0);
            }
        }
        if let Some(m) = muted {
            guard.muted = m;
        }
        return *guard;
    }
    DspConfig::default()
}

// ---------------------------------------------------------------------------
// Demodulators
// ---------------------------------------------------------------------------

/// Polar discriminator FM demodulator scaled by `gain`.
pub fn demod_fm_scaled(samples: &[(f64, f64)], gain: f32) -> Vec<f32> {
    if samples.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(samples.len() - 1);
    let mut prev = samples[0];
    for &(re, im) in &samples[1..] {
        let conj_re = re * prev.0 + im * prev.1;
        let conj_im = im * prev.0 - re * prev.1;
        let phase_delta = conj_im.atan2(conj_re);
        let v = ((phase_delta / std::f64::consts::PI) as f32 * gain).clamp(-1.0, 1.0);
        out.push(v);
        prev = (re, im);
    }
    out
}

/// First-order IIR de-emphasis filter for broadcast WFM (`tau_us` = 50 or 75 us).
pub fn apply_deemphasis(samples: &mut [f32], sample_rate_hz: f32, tau_us: f32) {
    if samples.is_empty() || sample_rate_hz <= 0.0 || tau_us <= 0.0 {
        return;
    }
    let dt = 1.0 / sample_rate_hz;
    let tau = tau_us * 1e-6;
    let alpha = (dt / (tau + dt)).clamp(0.001, 1.0);
    let mut state = 0.0f32;
    for s in samples.iter_mut() {
        state += alpha * (*s - state);
        *s = state;
    }
}

/// Envelope AM demodulator with single-pole DC blocker.
pub fn demod_am_dc_blocked(samples: &[(f64, f64)]) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(samples.len());
    let mut prev_x = samples[0].0.hypot(samples[0].1);
    let mut prev_y = 0.0f64;
    for &(re, im) in samples {
        let mag = re.hypot(im);
        let y = mag - prev_x + 0.995 * prev_y;
        prev_x = mag;
        prev_y = y;
        out.push((y as f32).clamp(-1.0, 1.0));
    }
    out
}

/// Single-sideband (USB or LSB) demodulator via quadrature frequency shift + LPF.
pub fn demod_ssb(samples: &[(f64, f64)], sample_rate_hz: f64, upper: bool) -> Vec<f32> {
    if samples.is_empty() || sample_rate_hz <= 0.0 {
        return Vec::new();
    }
    // Shift by 1.35 kHz center of 2.7 kHz voice passband so USB/LSB mirrors cleanly.
    let shift_hz = if upper { 1_350.0 } else { -1_350.0 };
    let omega = TAU * shift_hz / sample_rate_hz;
    let mut out = Vec::with_capacity(samples.len());
    for (n, &(i, q)) in samples.iter().enumerate() {
        let ph = omega * n as f64;
        let (s, c) = ph.sin_cos();
        let audio = if upper { i * c - q * s } else { i * c + q * s };
        out.push((audio as f32).clamp(-1.0, 1.0));
    }
    out
}

/// CW demodulator: mixes complex baseband with a BFO tone (`bfo_hz`, default 700 Hz).
pub fn demod_cw(samples: &[(f64, f64)], sample_rate_hz: f64, bfo_hz: f64) -> Vec<f32> {
    if samples.is_empty() || sample_rate_hz <= 0.0 {
        return Vec::new();
    }
    let omega = TAU * bfo_hz / sample_rate_hz;
    let mut out = Vec::with_capacity(samples.len());
    for (n, &(i, q)) in samples.iter().enumerate() {
        let (s, c) = (omega * n as f64).sin_cos();
        let beat = i * c - q * s;
        out.push((beat as f32).clamp(-1.0, 1.0));
    }
    out
}

/// Compute block RMS power in dBFS from complex IQ samples.
pub fn iq_power_dbfs(samples: &[(f64, f64)]) -> f32 {
    if samples.is_empty() {
        return -120.0;
    }
    let sum_sq: f64 = samples.iter().map(|(i, q)| i * i + q * q).sum();
    let rms = (sum_sq / samples.len() as f64).sqrt();
    if rms <= 1e-12 {
        -120.0
    } else {
        (20.0 * rms.log10()).clamp(-120.0, 0.0) as f32
    }
}

/// Apply envelope-tracking AGC to a mono audio buffer in place.
pub fn apply_agc(audio: &mut [f32], speed: AgcSpeed) {
    if speed == AgcSpeed::Off || audio.is_empty() {
        return;
    }
    let (attack, release) = speed.attack_release();
    let target = 0.35f32;
    let mut env = 0.05f32;
    for s in audio.iter_mut() {
        let mag = s.abs();
        let coeff = if mag > env { attack } else { release };
        env += coeff * (mag - env);
        let gain = (target / env.max(0.005)).min(24.0);
        *s = (*s * gain).clamp(-0.98, 0.98);
    }
}

/// Boxcar decimation from IQ rate down to mono audio rate.
pub fn decimate_mono(audio: &[f32], factor: usize) -> Vec<f32> {
    if factor <= 1 || audio.is_empty() {
        return audio.to_vec();
    }
    audio
        .chunks(factor)
        .map(|chunk| chunk.iter().sum::<f32>() / chunk.len() as f32)
        .collect()
}

/// Full DSP chain for one IQ block: squelch check -> demod -> decimate -> de-emphasis -> AGC.
pub fn process_iq_block(
    samples: &[(f64, f64)],
    iq_sample_rate_hz: f64,
    decimation: usize,
    cfg: DspConfig,
) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let audio_rate = (iq_sample_rate_hz / decimation.max(1) as f64).max(1_000.0) as f32;
    let block_db = iq_power_dbfs(samples);
    if block_db < cfg.squelch_db {
        let out_len = (samples.len() / decimation.max(1)).max(1);
        return vec![0.0; out_len];
    }

    let raw = match cfg.mode {
        DemodMode::Wfm => demod_fm_scaled(samples, 1.0),
        DemodMode::Nfm => demod_fm_scaled(samples, 3.5),
        DemodMode::Am => demod_am_dc_blocked(samples),
        DemodMode::Usb => demod_ssb(samples, iq_sample_rate_hz, true),
        DemodMode::Lsb => demod_ssb(samples, iq_sample_rate_hz, false),
        DemodMode::Cw => demod_cw(samples, iq_sample_rate_hz, cfg.cw_bfo_hz),
    };
    let mut audio = decimate_mono(&raw, decimation);
    if cfg.mode == DemodMode::Wfm {
        apply_deemphasis(&mut audio, audio_rate, cfg.deemphasis_us);
    }
    apply_agc(&mut audio, cfg.agc);
    if cfg.muted {
        audio.fill(0.0);
    } else if (cfg.volume - 1.0).abs() > 1e-4 {
        for s in &mut audio {
            *s = (*s * cfg.volume).clamp(-0.98, 0.98);
        }
    }
    update_audio_vu(&audio);
    audio
}

static AUDIO_VU: OnceLock<Mutex<(f32, f32)>> = OnceLock::new();

fn update_audio_vu(samples: &[f32]) {
    if samples.is_empty() {
        return;
    }
    let mut sum_sq = 0.0f32;
    let mut peak = 0.0f32;
    for &s in samples {
        let a = s.abs();
        sum_sq += a * a;
        if a > peak {
            peak = a;
        }
    }
    let rms = (sum_sq / samples.len() as f32).sqrt().clamp(0.0, 1.0);
    if let Ok(mut guard) = AUDIO_VU.get_or_init(|| Mutex::new((0.0, 0.0))).lock() {
        *guard = (rms, peak.clamp(0.0, 1.0));
    }
}

/// Latest `(rms, peak)` normalized `0.0..=1.0` audio VU meter levels.
pub fn current_audio_vu() -> (f32, f32) {
    AUDIO_VU
        .get_or_init(|| Mutex::new((0.0, 0.0)))
        .lock()
        .map(|g| *g)
        .unwrap_or((0.0, 0.0))
}

// ---------------------------------------------------------------------------
// Bounded live PCM tap (feeds WAV recorder & live-air symbol decoders)
// ---------------------------------------------------------------------------

const LIVE_PCM_CAP: usize = 48_000 * 4;

struct LivePcmRing {
    sample_rate: u32,
    samples: VecDeque<f32>,
}

static LIVE_PCM: OnceLock<Mutex<LivePcmRing>> = OnceLock::new();

fn pcm_ring() -> &'static Mutex<LivePcmRing> {
    LIVE_PCM.get_or_init(|| {
        Mutex::new(LivePcmRing {
            sample_rate: 48_000,
            samples: VecDeque::with_capacity(LIVE_PCM_CAP.min(16_384)),
        })
    })
}

/// Append demodulated mono PCM into the bounded live ring buffer.
pub fn push_live_pcm(sample_rate: u32, samples: &[f32]) {
    if samples.is_empty() {
        return;
    }
    if let Ok(mut guard) = pcm_ring().lock() {
        guard.sample_rate = sample_rate.max(8_000);
        for &s in samples {
            if guard.samples.len() >= LIVE_PCM_CAP {
                guard.samples.pop_front();
            }
            guard.samples.push_back(s);
        }
    }
}

/// Snapshot the latest demodulated mono PCM buffer and its sample rate.
pub fn snapshot_live_pcm() -> (u32, Vec<f32>) {
    match pcm_ring().lock() {
        Ok(guard) => (guard.sample_rate, guard.samples.iter().copied().collect()),
        Err(_) => (48_000, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carrier(n: usize, sr: f64, offset_hz: f64, amp: f64) -> Vec<(f64, f64)> {
        (0..n)
            .map(|k| {
                let ph = TAU * offset_hz * k as f64 / sr;
                (amp * ph.cos(), amp * ph.sin())
            })
            .collect()
    }

    #[test]
    fn all_demod_modes_parse_and_roundtrip() {
        for name in ["wfm", "nfm", "am", "usb", "lsb", "cw"] {
            let parsed = DemodMode::parse(name);
            assert!(parsed.is_ok(), "mode {name} should parse");
            if let Ok(m) = parsed {
                assert_eq!(m.as_str(), name);
            }
        }
        assert_eq!(DemodMode::parse("fm").ok(), Some(DemodMode::Wfm));
        assert!(DemodMode::parse("tetra").is_err());
    }

    #[test]
    fn squelch_mutes_weak_signals_and_passes_strong_ones() {
        let weak = carrier(256, 48_000.0, 1_000.0, 1e-4); // ~ -80 dBFS
        let cfg = DspConfig {
            mode: DemodMode::Nfm,
            squelch_db: -40.0,
            agc: AgcSpeed::Off,
            ..DspConfig::default()
        };
        let muted = process_iq_block(&weak, 48_000.0, 1, cfg);
        assert!(muted.iter().all(|&s| s == 0.0));

        let strong = carrier(256, 48_000.0, 1_000.0, 0.5); // ~ -6 dBFS
        let open = process_iq_block(&strong, 48_000.0, 1, cfg);
        assert!(open.iter().any(|&s| s.abs() > 0.01));
    }

    #[test]
    fn ssb_cw_and_agc_produce_bounded_audio() {
        let iq = carrier(1024, 48_000.0, 1_500.0, 0.25);
        for mode in [
            DemodMode::Wfm,
            DemodMode::Nfm,
            DemodMode::Am,
            DemodMode::Usb,
            DemodMode::Lsb,
            DemodMode::Cw,
        ] {
            let cfg = DspConfig {
                mode,
                squelch_db: -120.0,
                agc: AgcSpeed::Fast,
                ..DspConfig::default()
            };
            let audio = process_iq_block(&iq, 48_000.0, 2, cfg);
            assert!(!audio.is_empty());
            assert!(audio.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        }
    }

    #[test]
    fn live_pcm_ring_snapshots_pushed_samples() {
        push_live_pcm(48_000, &[0.1, 0.2, -0.3]);
        let (sr, buf) = snapshot_live_pcm();
        assert_eq!(sr, 48_000);
        assert!(buf.len() >= 3);
    }
}
