//! `cpal` audio relay + pure-Rust FM/AM IQ demodulator.
//!
//! Probes the host default audio output device via `cpal`, and provides
//! polar-discriminator FM and envelope AM demodulation from complex IQ samples.
//! When `rtl_tcp` is reachable (and mock mode is not forced), a background
//! producer thread streams live u8 IQ from `rtl_tcp`, demodulates and decimates
//! it, and feeds the non-blocking `cpal` callback over a bounded channel.
//! Otherwise (or when mock is forced), deterministic `MockIq` drives the relay.

use crate::error::DeviceError;
use crate::import::{LegacyConfig, MockSetting};
use crate::rtl_tcp;
use crate::sdr::{self, Gain, MockIq};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioMode {
    Fm,
    Nfm,
    Am,
    Usb,
    Lsb,
    Cw,
}

impl AudioMode {
    pub fn parse(raw: &str) -> Result<Self, DeviceError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "fm" | "wfm" => Ok(Self::Fm),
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

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fm => "wfm",
            Self::Nfm => "nfm",
            Self::Am => "am",
            Self::Usb => "usb",
            Self::Lsb => "lsb",
            Self::Cw => "cw",
        }
    }

    pub fn to_demod(self) -> crate::dsp::DemodMode {
        match self {
            Self::Fm => crate::dsp::DemodMode::Wfm,
            Self::Nfm => crate::dsp::DemodMode::Nfm,
            Self::Am => crate::dsp::DemodMode::Am,
            Self::Usb => crate::dsp::DemodMode::Usb,
            Self::Lsb => crate::dsp::DemodMode::Lsb,
            Self::Cw => crate::dsp::DemodMode::Cw,
        }
    }
}

/// Polar discriminator FM demodulator: instantaneous phase delta scaled to `[-1, 1]`.
pub fn demod_fm(samples: &[(f64, f64)]) -> Vec<f32> {
    if samples.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(samples.len() - 1);
    let mut prev = samples[0];
    for &(re, im) in &samples[1..] {
        let conj_re = re * prev.0 + im * prev.1;
        let conj_im = im * prev.0 - re * prev.1;
        let phase_delta = conj_im.atan2(conj_re);
        out.push((phase_delta / std::f64::consts::PI) as f32);
        prev = (re, im);
    }
    out
}

/// Envelope AM demodulator with DC-blocking mean removal.
pub fn demod_am(samples: &[(f64, f64)]) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let mags: Vec<f64> = samples.iter().map(|(re, im)| re.hypot(*im)).collect();
    let mean = mags.iter().sum::<f64>() / mags.len() as f64;
    mags.into_iter()
        .map(|m| ((m - mean) as f32).clamp(-1.0, 1.0))
        .collect()
}

/// Simple boxcar decimator from IQ sample rate down to audio rate.
pub fn decimate_mono(audio: &[f32], factor: usize) -> Vec<f32> {
    if factor <= 1 || audio.is_empty() {
        return audio.to_vec();
    }
    audio
        .chunks(factor)
        .map(|chunk| chunk.iter().sum::<f32>() / chunk.len() as f32)
        .collect()
}

/// Demodulate and decimate one IQ block into mono `f32` audio samples using the measured IQ sample rate.
pub fn demod_iq_block_at_rate(
    samples: &[(f64, f64)],
    iq_rate_hz: f64,
    mode: AudioMode,
    decimation: usize,
) -> Vec<f32> {
    let mut cfg = crate::dsp::current_config();
    cfg.mode = mode.to_demod();
    crate::dsp::process_iq_block(samples, iq_rate_hz.max(8_000.0), decimation, cfg)
}

/// Demodulate and decimate one IQ block into mono `f32` audio samples using the active DSP config.
pub fn demod_iq_block(samples: &[(f64, f64)], mode: AudioMode, decimation: usize) -> Vec<f32> {
    let iq_rate = (48_000.0 * decimation.max(1) as f64).max(48_000.0);
    demod_iq_block_at_rate(samples, iq_rate, mode, decimation)
}

enum AudioCtrl {
    Stop,
}

struct AudioState {
    running: bool,
    mode: AudioMode,
    device_name: Option<String>,
    sample_rate: u32,
    source: String,
    tuner: Option<String>,
    ctrl: Option<Sender<AudioCtrl>>,
    stop_flag: Option<Arc<AtomicBool>>,
}

static AUDIO_STATE: OnceLock<Mutex<AudioState>> = OnceLock::new();

fn audio_lock() -> &'static Mutex<AudioState> {
    AUDIO_STATE.get_or_init(|| {
        Mutex::new(AudioState {
            running: false,
            mode: AudioMode::Fm,
            device_name: None,
            sample_rate: 48_000,
            source: "synthetic_iq".to_string(),
            tuner: None,
            ctrl: None,
            stop_flag: None,
        })
    })
}

/// The sound system. Use this instead of cpal's own `default_host`.
///
/// On Windows cpal keeps one device list for the whole program, made by the first thread that
/// asks. Windows takes it away when that thread ends and no other one uses the sound system; on
/// a computer without a sound device the next question then ends the program (BUG-148). So the
/// first question comes from a thread that stays.
pub fn sound_host() -> cpal::Host {
    static KEEPER: std::sync::Once = std::sync::Once::new();
    KEEPER.call_once(|| {
        let (ready, wait) = std::sync::mpsc::channel();
        let keeper = std::thread::Builder::new()
            .name("sound-system".into())
            .spawn(move || {
                let _ = cpal::default_host().default_output_device();
                let _ = ready.send(());
                loop {
                    std::thread::park();
                }
            });
        if keeper.is_ok() {
            let _ = wait.recv();
        }
    });
    cpal::default_host()
}

pub fn probe_default_output() -> (Option<String>, u32) {
    let host = sound_host();
    let Some(device) = host.default_output_device() else {
        return (None, 48_000);
    };
    let name = device.name().ok();
    let rate = device
        .default_output_config()
        .map(|c| c.sample_rate().0)
        .unwrap_or(48_000);
    (name, rate)
}

pub fn status() -> Value {
    let (probed_name, probed_rate) = probe_default_output();
    let guard = match audio_lock().lock() {
        Ok(g) => g,
        Err(_) => {
            return json!({ "success": false, "status": "error", "error": "audio state lock poisoned" });
        }
    };
    json!({
        "success": true,
        "running": guard.running,
        "mode": guard.mode.as_str(),
        "source": guard.source,
        "tuner": guard.tuner,
        "device": guard.device_name.clone().or(probed_name),
        "sample_rate": if guard.running { guard.sample_rate } else { probed_rate },
        "available": guard.device_name.is_some() || probed_rate > 0,
    })
}

pub fn start(mode_str: &str) -> Result<Value, DeviceError> {
    let mode = AudioMode::parse(mode_str)?;
    let mut guard = audio_lock()
        .lock()
        .map_err(|_| DeviceError::Protocol("audio state lock poisoned".to_string()))?;
    if guard.running {
        return Ok(json!({
            "success": true,
            "running": true,
            "already_running": true,
            "mode": guard.mode.as_str(),
            "source": guard.source,
            "tuner": guard.tuner,
            "device": guard.device_name,
            "sample_rate": guard.sample_rate,
        }));
    }

    let host = sound_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| DeviceError::Offline("no default cpal audio output device".to_string()))?;
    let device_name = device.name().ok();
    let config = device
        .default_output_config()
        .map_err(|e| DeviceError::Protocol(format!("cpal default_output_config: {e}")))?;
    let sample_rate = config.sample_rate().0;
    let channels = config.channels() as usize;

    // Resolve live rtl_tcp vs synthetic IQ before opening the cpal stream.
    let cfg = LegacyConfig::resolve();
    let dev_snapshot = sdr::device().ok().map(|d| d.clone());
    let setting = dev_snapshot.as_ref().map(|d| d.mock).unwrap_or(cfg.mock);
    let center_hz = dev_snapshot
        .as_ref()
        .map(|d| d.center_freq_hz)
        .unwrap_or(sdr::DEFAULT_CENTER_FREQ_HZ);
    let gain = dev_snapshot
        .as_ref()
        .map(|d| d.gain.clone())
        .unwrap_or(Gain::Auto);
    let ppm = dev_snapshot
        .as_ref()
        .map(|d| d.freq_correction_ppm)
        .unwrap_or(sdr::DEFAULT_FREQ_CORRECTION_PPM);

    // 5x audio rate (e.g. 240 kHz for 48 kHz audio): wide enough for WFM/AM, exact integer decimation.
    let decimation = 5usize;
    let iq_rate_hz = (sample_rate as usize * decimation) as f64;

    let front = dev_snapshot
        .as_ref()
        .map(|d| d.front)
        .unwrap_or(sdr::FrontEnd::Rtl);
    let rsp_live = if front == sdr::FrontEnd::Rsp1b {
        Some(crate::rsp_tcp::open_sync_stream(
            "127.0.0.1",
            crate::rsp_tcp::DEFAULT_PORT,
            center_hz,
            &gain,
        )?)
    } else {
        None
    };
    let rsp_decimation =
        (crate::rsp_tcp::SAMPLE_RATE_HZ as usize / sample_rate.max(1) as usize).max(1);

    let live_conn = if rsp_live.is_some() {
        None
    } else {
        match setting {
            MockSetting::Enabled => None,
            MockSetting::Auto => rtl_tcp::open_sync_stream(
                &cfg.rtl_host,
                cfg.rtl_port,
                center_hz,
                iq_rate_hz,
                &gain,
                ppm,
            )
            .ok(),
            MockSetting::Disabled => Some(rtl_tcp::open_sync_stream(
                &cfg.rtl_host,
                cfg.rtl_port,
                center_hz,
                iq_rate_hz,
                &gain,
                ppm,
            )?),
        }
    };

    let (source_label, tuner_name) = if rsp_live.is_some() {
        ("rsp1b".to_string(), Some("RSP1B".to_string()))
    } else {
        match &live_conn {
            Some((hdr, _)) => ("rtl_tcp".to_string(), Some(hdr.tuner_name().to_string())),
            None => ("synthetic_iq".to_string(), None),
        }
    };

    let stop_flag = Arc::new(AtomicBool::new(false));
    let (pcm_tx, pcm_rx) = mpsc::sync_channel::<Vec<f32>>(16);

    if let Some((_, mut tcp_stream)) = rsp_live {
        let stop_reader = Arc::clone(&stop_flag);
        let rsp_mode = mode;
        std::thread::Builder::new()
            .name("sdrcraft-rsp-audio".to_string())
            .spawn(move || {
                let iq_samples = ((sample_rate as usize / 50) * rsp_decimation).max(512);
                let mut raw = vec![0u8; iq_samples * 4];
                while !stop_reader.load(Ordering::Relaxed) {
                    match tcp_stream.read_exact(&mut raw) {
                        Ok(()) => {
                            let iq = crate::rsp_tcp::decode_i16_iq(&raw);
                            let pcm = demod_iq_block_at_rate(
                                &iq,
                                crate::rsp_tcp::SAMPLE_RATE_HZ as f64,
                                rsp_mode,
                                rsp_decimation,
                            );
                            crate::dsp::push_live_pcm(sample_rate, &pcm);
                            if pcm_tx.try_send(pcm).is_err() {}
                        }
                        Err(e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut =>
                        {
                            continue;
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|e| DeviceError::Protocol(format!("spawn rsp audio thread: {e}")))?;
    } else if let Some((_, mut tcp_stream)) = live_conn {
        let stop_reader = Arc::clone(&stop_flag);
        std::thread::Builder::new()
            .name("sdrcraft-rtl-audio".to_string())
            .spawn(move || {
                // ~20 ms of IQ samples per read (2 bytes per I/Q pair).
                let iq_samples = ((sample_rate as usize / 50) * decimation).max(512);
                let mut raw = vec![0u8; iq_samples * 2];
                while !stop_reader.load(Ordering::Relaxed) {
                    match tcp_stream.read_exact(&mut raw) {
                        Ok(()) => {
                            let iq = rtl_tcp::decode_u8_iq(&raw);
                            let pcm = demod_iq_block_at_rate(&iq, iq_rate_hz, mode, decimation);
                            crate::dsp::push_live_pcm(sample_rate, &pcm);
                            if pcm_tx.try_send(pcm).is_err() {
                                // Drop frame on backpressure rather than stalling TCP read.
                            }
                        }
                        Err(e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut =>
                        {
                            continue;
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|e| DeviceError::Protocol(format!("spawn rtl_tcp audio thread: {e}")))?;
    } else {
        drop(pcm_tx);
    }

    let use_live = tuner_name.is_some();
    let (tx, rx) = mpsc::channel::<AudioCtrl>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();

    std::thread::Builder::new()
        .name("sdrcraft-cpal".to_string())
        .spawn(move || {
            let mut iq = MockIq::new(iq_rate_hz, center_hz, 42);
            let mut pending_pcm: VecDeque<f32> = VecDeque::with_capacity(4096);
            let stream_res = device.build_output_stream(
                &config.into(),
                move |data: &mut [f32], _| {
                    let ch_count = channels.max(1);
                    let frames = data.len() / ch_count;
                    if use_live {
                        while pending_pcm.len() < frames {
                            match pcm_rx.try_recv() {
                                Ok(chunk) => pending_pcm.extend(chunk),
                                Err(_) => break,
                            }
                        }
                        for frame in data.chunks_mut(ch_count) {
                            let sample = pending_pcm.pop_front().unwrap_or(0.0) * 0.25;
                            for ch in frame {
                                *ch = sample;
                            }
                        }
                    } else {
                        let raw = iq.generate(frames * decimation + 1);
                        let audio = demod_iq_block(&raw, mode, decimation);
                        for (i, frame) in data.chunks_mut(ch_count).enumerate() {
                            let sample = audio.get(i).copied().unwrap_or(0.0) * 0.15;
                            for ch in frame {
                                *ch = sample;
                            }
                        }
                    }
                },
                |err| {
                    eprintln!("cpal stream error: {err}");
                },
                None,
            );
            let stream = match stream_res {
                Ok(s) => s,
                Err(e) => {
                    let _ = ready_tx.send(Err(format!("cpal build_output_stream: {e}")));
                    return;
                }
            };
            if let Err(e) = stream.play() {
                let _ = ready_tx.send(Err(format!("cpal stream.play: {e}")));
                return;
            }
            let _ = ready_tx.send(Ok(()));
            let _ = rx.recv();
            drop(stream);
        })
        .map_err(|e| DeviceError::Protocol(format!("spawn audio thread: {e}")))?;

    match ready_rx.recv() {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            stop_flag.store(true, Ordering::Relaxed);
            return Err(DeviceError::Protocol(e));
        }
        Err(_) => {
            stop_flag.store(true, Ordering::Relaxed);
            return Err(DeviceError::Protocol(
                "audio thread exited before ready".to_string(),
            ));
        }
    }

    guard.running = true;
    guard.mode = mode;
    guard.device_name = device_name.clone();
    guard.sample_rate = sample_rate;
    guard.source = source_label.clone();
    guard.tuner = tuner_name.clone();
    guard.ctrl = Some(tx);
    guard.stop_flag = Some(stop_flag);

    Ok(json!({
        "success": true,
        "running": true,
        "mode": mode.as_str(),
        "source": source_label,
        "tuner": tuner_name,
        "device": device_name,
        "sample_rate": sample_rate,
    }))
}

pub fn stop() -> Result<Value, DeviceError> {
    let mut guard = audio_lock()
        .lock()
        .map_err(|_| DeviceError::Protocol("audio state lock poisoned".to_string()))?;
    if let Some(flag) = guard.stop_flag.take() {
        flag.store(true, Ordering::Relaxed);
    }
    if let Some(tx) = guard.ctrl.take() {
        let _ = tx.send(AudioCtrl::Stop);
    }
    guard.running = false;
    Ok(json!({
        "success": true,
        "running": false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    #[test]
    fn fm_demod_extracts_constant_tone_offset() {
        let mut iq = Vec::new();
        for k in 0..64 {
            let phase = 0.25 * k as f64;
            iq.push((phase.cos(), phase.sin()));
        }
        let audio = demod_fm(&iq);
        assert_eq!(audio.len(), 63);
        let expected = (0.25 / std::f64::consts::PI) as f32;
        assert!((audio[10] - expected).abs() < 1e-4);
    }

    #[test]
    fn am_demod_and_decimate_work() {
        let iq: Vec<(f64, f64)> = (0..16)
            .map(|k| {
                let env = if k % 2 == 0 { 1.0 } else { 0.5 };
                (env, 0.0)
            })
            .collect();
        let am = demod_am(&iq);
        assert_eq!(am.len(), 16);
        assert!((am[0] - 0.25).abs() < 1e-5);
        assert!((am[1] + 0.25).abs() < 1e-5);
        let dec = decimate_mono(&am, 2);
        assert_eq!(dec.len(), 8);
        assert!(dec[0].abs() < 1e-5);
    }

    #[test]
    fn audio_mode_rejects_unknown() {
        assert_eq!(AudioMode::parse("FM").ok(), Some(AudioMode::Fm));
        assert_eq!(AudioMode::parse("am").ok(), Some(AudioMode::Am));
        assert!(AudioMode::parse("tetra").is_err());
    }

    #[test]
    fn sync_rtl_tcp_stream_feeds_demod_iq_block() {
        let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
            return;
        };
        let Ok(addr) = listener.local_addr() else {
            return;
        };
        let server = std::thread::spawn(move || {
            if let Ok((mut sock, _)) = listener.accept() {
                let mut hdr = [0u8; 12];
                hdr[0..4].copy_from_slice(b"RTL0");
                hdr[4..8].copy_from_slice(&5u32.to_be_bytes());
                hdr[8..12].copy_from_slice(&29u32.to_be_bytes());
                let _ = sock.write_all(&hdr);
                let mut cmd_buf = [0u8; 15];
                let _ = sock.read_exact(&mut cmd_buf);
                let mut iq = Vec::with_capacity(200);
                for k in 0..100 {
                    let phase = 0.2 * k as f64;
                    let i = ((phase.cos() * 100.0) + 127.5).round().clamp(0.0, 255.0) as u8;
                    let q = ((phase.sin() * 100.0) + 127.5).round().clamp(0.0, 255.0) as u8;
                    iq.push(i);
                    iq.push(q);
                }
                let _ = sock.write_all(&iq);
            }
        });

        let opened = rtl_tcp::open_sync_stream(
            "127.0.0.1",
            addr.port(),
            98_000_000.0,
            240_000.0,
            &Gain::Auto,
            0,
        );
        assert!(opened.is_ok());
        if let Ok((hdr, mut stream)) = opened {
            assert_eq!(hdr.tuner_name(), "R820T");
            let mut buf = vec![0u8; 200];
            assert!(stream.read_exact(&mut buf).is_ok());
            let iq = rtl_tcp::decode_u8_iq(&buf);
            let pcm = demod_iq_block(&iq, AudioMode::Fm, 5);
            assert!(!pcm.is_empty());
            assert!(pcm[2] > 0.01);
        }
        let _ = server.join();
    }
}
