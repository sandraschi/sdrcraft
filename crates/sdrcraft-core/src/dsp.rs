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
    /// Software VFO frequency offset in Hz inside the visible IQ span (SDR++ style).
    pub vfo_offset_hz: f64,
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
            vfo_offset_hz: 0.0,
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
            "vfo_offset_hz": self.vfo_offset_hz,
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

/// Update the software VFO offset (Hz) inside the visible IQ passband.
pub fn set_vfo_offset(offset_hz: f64) -> DspConfig {
    if let Ok(mut guard) = DSP_CONFIG
        .get_or_init(|| Mutex::new(DspConfig::default()))
        .lock()
    {
        if offset_hz.is_finite() {
            guard.vfo_offset_hz = offset_hz.clamp(-1_000_000.0, 1_000_000.0);
        }
        return *guard;
    }
    DspConfig::default()
}

// ---------------------------------------------------------------------------
// Anti-aliasing FIR & frequency translation
// ---------------------------------------------------------------------------

/// Design a Hamming-windowed sinc low-pass FIR filter normalized to unit DC gain.
pub fn design_lowpass_fir(taps: usize, cutoff_hz: f64, sample_rate_hz: f64) -> Vec<f64> {
    let n = if taps.is_multiple_of(2) {
        taps + 1
    } else {
        taps.max(3)
    };
    let fc = (cutoff_hz / sample_rate_hz.max(1.0)).clamp(0.001, 0.49);
    let m = (n - 1) as f64 * 0.5;
    let mut h = Vec::with_capacity(n);
    let mut sum = 0.0f64;
    for i in 0..n {
        let k = i as f64 - m;
        let sinc = if k.abs() < 1e-12 {
            2.0 * fc
        } else {
            (TAU * fc * k).sin() / (std::f64::consts::PI * k)
        };
        let win = 0.54 - 0.46 * (TAU * i as f64 / (n - 1) as f64).cos();
        let val = sinc * win;
        sum += val;
        h.push(val);
    }
    if sum.abs() > 1e-12 {
        for v in &mut h {
            *v /= sum;
        }
    }
    h
}

/// Shift complex IQ by `-offset_hz` so a carrier at `+offset_hz` moves to DC.
pub fn mix_iq_offset(
    samples: &[(f64, f64)],
    sample_rate_hz: f64,
    offset_hz: f64,
) -> Vec<(f64, f64)> {
    if samples.is_empty() || sample_rate_hz <= 0.0 || offset_hz.abs() < 0.5 {
        return samples.to_vec();
    }
    let omega = -TAU * offset_hz / sample_rate_hz;
    samples
        .iter()
        .enumerate()
        .map(|(n, &(i, q))| {
            let (s, c) = (omega * n as f64).sin_cos();
            (i * c - q * s, i * s + q * c)
        })
        .collect()
}

/// Apply a complex low-pass FIR and decimate by `factor` in one pass.
pub fn decimate_iq_fir(
    samples: &[(f64, f64)],
    factor: usize,
    cutoff_hz: f64,
    sample_rate_hz: f64,
    taps: usize,
) -> Vec<(f64, f64)> {
    if samples.is_empty() {
        return Vec::new();
    }
    let f = factor.max(1);
    let h = design_lowpass_fir(taps, cutoff_hz, sample_rate_hz);
    let half = h.len() / 2;
    let out_len = samples.len().div_ceil(f);
    let mut out = Vec::with_capacity(out_len);
    let n_in = samples.len();
    for out_idx in 0..out_len {
        let center = out_idx * f;
        let mut acc_i = 0.0f64;
        let mut acc_q = 0.0f64;
        for (k, &coef) in h.iter().enumerate() {
            let src = center as isize + k as isize - half as isize;
            if src >= 0 && (src as usize) < n_in {
                let (si, sq) = samples[src as usize];
                acc_i += si * coef;
                acc_q += sq * coef;
            }
        }
        out.push((acc_i, acc_q));
    }
    out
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

/// True Weaver single-sideband (USB or LSB) demodulator with complex FIR
/// opposite-sideband rejection.
///
/// 1. Shift desired sideband (`300..2700 Hz` for USB, `-2700..-300 Hz` for LSB)
///    to DC (`[-1200..+1200 Hz]`).
/// 2. Low-pass filter complex IQ at `1300 Hz` (63-tap Hamming sinc) to reject
///    the opposite sideband.
/// 3. Shift back by `+/-1500 Hz` and take the real part.
pub fn demod_ssb(samples: &[(f64, f64)], sample_rate_hz: f64, upper: bool) -> Vec<f32> {
    if samples.is_empty() || sample_rate_hz <= 0.0 {
        return Vec::new();
    }
    let center_shift = if upper { 1_500.0 } else { -1_500.0 };
    // Step 1: center desired sideband at DC.
    let shifted = mix_iq_offset(samples, sample_rate_hz, center_shift);
    // Step 2: reject opposite sideband with 63-tap complex LPF at 1300 Hz.
    let filtered = decimate_iq_fir(&shifted, 1, 1_300.0, sample_rate_hz, 63);
    // Step 3: restore audio frequency and extract real component.
    let omega = TAU * center_shift / sample_rate_hz;
    filtered
        .iter()
        .enumerate()
        .map(|(n, &(i, q))| {
            let (s, c) = (omega * n as f64).sin_cos();
            let audio = i * c - q * s;
            (audio as f32).clamp(-1.0, 1.0)
        })
        .collect()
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

/// Full DSP chain for one IQ block:
/// software VFO offset -> anti-aliasing FIR decimation -> squelch -> demod -> de-emphasis -> AGC -> volume/mute -> VU.
pub fn process_iq_block(
    samples: &[(f64, f64)],
    iq_sample_rate_hz: f64,
    decimation: usize,
    cfg: DspConfig,
) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let dec = decimation.max(1);
    let audio_rate_f64 = (iq_sample_rate_hz / dec as f64).max(1_000.0);
    let audio_rate = audio_rate_f64 as f32;

    // 1. Software VFO frequency translation inside the visible IQ span.
    let shifted = if cfg.vfo_offset_hz.abs() >= 0.5 {
        mix_iq_offset(samples, iq_sample_rate_hz, cfg.vfo_offset_hz)
    } else {
        samples.to_vec()
    };

    // 2. Anti-aliasing FIR decimation on complex IQ before narrowband demod.
    // WFM needs ~100 kHz RF passband before polar discrimination; narrowband modes
    // decimate cleanly to audio rate first so FIR + Weaver SSB run at audio rate.
    let mut audio = match cfg.mode {
        DemodMode::Wfm => {
            let block_db = iq_power_dbfs(&shifted);
            if block_db < cfg.squelch_db {
                let out_len = (shifted.len() / dec).max(1);
                let zeros = vec![0.0; out_len];
                update_audio_vu(&zeros);
                return zeros;
            }
            // Pre-filter to ~120 kHz if IQ rate is wide, then FM-discriminate and decimate.
            let pre_dec = ((iq_sample_rate_hz / 240_000.0).floor() as usize).max(1);
            let pre_iq = if pre_dec > 1 && pre_dec < dec {
                decimate_iq_fir(&shifted, pre_dec, 100_000.0, iq_sample_rate_hz, 31)
            } else {
                shifted
            };
            let raw = demod_fm_scaled(&pre_iq, 1.0);
            let rem_dec = (dec / pre_dec.min(dec)).max(1);
            let mut mono = decimate_mono(&raw, rem_dec);
            apply_deemphasis(&mut mono, audio_rate, cfg.deemphasis_us);
            mono
        }
        DemodMode::Nfm | DemodMode::Am | DemodMode::Usb | DemodMode::Lsb | DemodMode::Cw => {
            let cutoff = (cfg.mode.default_passband_khz() * 500.0)
                .min(audio_rate_f64 * 0.42)
                .max(400.0);
            let bb = if dec > 1 {
                decimate_iq_fir(&shifted, dec, cutoff, iq_sample_rate_hz, 31)
            } else {
                shifted
            };
            let block_db = iq_power_dbfs(&bb);
            if block_db < cfg.squelch_db {
                let zeros = vec![0.0; bb.len().max(1)];
                update_audio_vu(&zeros);
                return zeros;
            }
            match cfg.mode {
                DemodMode::Nfm => demod_fm_scaled(&bb, 3.5),
                DemodMode::Am => demod_am_dc_blocked(&bb),
                DemodMode::Usb => demod_ssb(&bb, audio_rate_f64, true),
                DemodMode::Lsb => demod_ssb(&bb, audio_rate_f64, false),
                DemodMode::Cw => demod_cw(&bb, audio_rate_f64, cfg.cw_bfo_hz),
                DemodMode::Wfm => Vec::new(),
            }
        }
    };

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

    #[test]
    fn weaver_ssb_rejects_opposite_sideband() {
        let sr = 16_000.0;
        let usb_tone = carrier(2048, sr, 1_000.0, 0.5);
        let lsb_tone = carrier(2048, sr, -1_000.0, 0.5);
        let rms = |v: &[f32]| -> f64 {
            // Skip filter edge transients.
            let mid = &v[128..v.len().saturating_sub(128)];
            let s: f64 = mid.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
            (s / mid.len().max(1) as f64).sqrt()
        };

        let usb_pass = rms(&demod_ssb(&usb_tone, sr, true));
        let usb_rej = rms(&demod_ssb(&lsb_tone, sr, true));
        assert!(
            usb_pass > usb_rej * 15.0,
            "USB must reject LSB by >23 dB (pass={usb_pass:.4}, rej={usb_rej:.4})"
        );

        let lsb_pass = rms(&demod_ssb(&lsb_tone, sr, false));
        let lsb_rej = rms(&demod_ssb(&usb_tone, sr, false));
        assert!(
            lsb_pass > lsb_rej * 15.0,
            "LSB must reject USB by >23 dB (pass={lsb_pass:.4}, rej={lsb_rej:.4})"
        );
    }

    #[test]
    fn anti_alias_fir_attenuates_out_of_band_tone() {
        let sr = 48_000.0;
        let in_band = carrier(1024, sr, 1_000.0, 0.5);
        let out_band = carrier(1024, sr, 18_000.0, 0.5);
        let p_in = iq_power_dbfs(&decimate_iq_fir(&in_band, 4, 4_000.0, sr, 31));
        let p_out = iq_power_dbfs(&decimate_iq_fir(&out_band, 4, 4_000.0, sr, 31));
        assert!(
            p_in - p_out > 20.0,
            "anti-alias FIR should reject out-of-band by >20 dB (in={p_in:.1}, out={p_out:.1})"
        );
    }
}
