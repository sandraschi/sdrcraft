//! Internal command handler implementations for `sdrcraft-core::dispatch`.

use crate::error::DeviceError;
use crate::{decode, dsp, fail, import, ok, recorder, rsp_tcp, rtl_tcp, sdr};
use serde_json::{json, Value};

pub(crate) fn decode_live(mode: &str, tone_hz: Option<f64>) -> Value {
    match mode.trim().to_ascii_lowercase().as_str() {
        "morse" | "cw" => {
            let (sr, pcm) = dsp::snapshot_live_pcm();
            if pcm.is_empty() {
                return fail(DeviceError::Offline(
                    "live PCM tap is empty; start audio relay first".to_string(),
                ));
            }
            let hz = tone_hz.unwrap_or(700.0);
            match decode::decode_morse_pcm(&pcm, sr, hz) {
                Ok(decoded) => ok(json!({
                    "success": true,
                    "live": true,
                    "source": "live_pcm_tap",
                    "mode": "morse",
                    "tone_hz": hz,
                    "sample_rate": sr,
                    "samples": pcm.len(),
                    "decoded": decoded,
                })),
                Err(e) => fail(DeviceError::Protocol(e)),
            }
        }
        other => fail(DeviceError::InvalidInput(format!(
            "Unsupported live decode mode '{other}'. Supported: morse"
        ))),
    }
}

pub(crate) fn load_sigmf_spectrum(path_str: &str) -> Value {
    let trimmed = path_str.trim();
    if trimmed.is_empty() || trimmed.contains("..") {
        return fail(DeviceError::InvalidInput(
            "valid .sigmf-meta path is required (no '..' traversal)".to_string(),
        ));
    }
    let meta_path = std::path::PathBuf::from(trimmed);
    let (meta, iq) = match recorder::read_sigmf_capture(&meta_path) {
        Ok(pair) => pair,
        Err(e) => return fail(e),
    };
    let sample_rate = meta["global"]["core:sample_rate"]
        .as_f64()
        .unwrap_or(sdr::DEFAULT_SAMPLE_RATE);
    let center_hz = meta["captures"][0]["core:frequency"]
        .as_f64()
        .unwrap_or(sdr::DEFAULT_CENTER_FREQ_HZ);
    let (freqs, power) = sdr::compute_spectrum(&iq, sample_rate);
    if let Ok(mut dev) = sdr::device() {
        dev.center_freq_hz = center_hz;
        dev.sample_rate = sample_rate;
    }
    ok(json!({
        "success": true,
        "source": "sigmf_file",
        "path": meta_path.display().to_string(),
        "center_freq_hz": center_hz,
        "sample_rate_hz": sample_rate,
        "samples": iq.len(),
        "frequencies": freqs,
        "power_db": power,
    }))
}

pub(crate) async fn record_snapshot(kind: &str) -> Value {
    let dir = recorder::default_recordings_dir();
    let ts = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let dev = sdr::device().ok().map(|d| d.clone());
    let center_hz = dev
        .as_ref()
        .map(|d| d.center_freq_hz)
        .unwrap_or(sdr::DEFAULT_CENTER_FREQ_HZ);
    let sample_rate = dev
        .as_ref()
        .map(|d| d.sample_rate)
        .unwrap_or(sdr::DEFAULT_SAMPLE_RATE);

    match kind.trim().to_ascii_lowercase().as_str() {
        "wav" | "audio" => {
            let (sr, mut pcm) = dsp::snapshot_live_pcm();
            let source = if pcm.is_empty() {
                let mut gen = sdr::MockIq::new(sample_rate, center_hz, 42);
                let iq = gen.generate(65_536);
                let dec = ((sample_rate / 48_000.0).round() as usize).max(1);
                pcm = dsp::process_iq_block(&iq, sample_rate, dec, dsp::current_config());
                "snapshot_iq"
            } else {
                "live_pcm_tap"
            };
            let path = dir.join(format!("sdrcraft_{ts}_{:.3}MHz.wav", center_hz / 1e6));
            match recorder::write_wav_16bit(&path, sr, &pcm) {
                Ok(bytes) => ok(json!({
                    "success": true,
                    "kind": "wav",
                    "source": source,
                    "path": path.display().to_string(),
                    "sample_rate": sr,
                    "samples": pcm.len(),
                    "bytes": bytes,
                })),
                Err(e) => fail(e),
            }
        }
        "sigmf" | "iq" => {
            let mut gen = sdr::MockIq::new(sample_rate, center_hz, 42);
            let iq = gen.generate(16_384);
            let stem = format!("sdrcraft_{ts}_{:.3}MHz", center_hz / 1e6);
            match recorder::write_sigmf_capture(
                &dir,
                &stem,
                center_hz,
                sample_rate,
                "SDRCraft Receiver",
                &iq,
            ) {
                Ok((meta_p, data_p, bytes)) => ok(json!({
                    "success": true,
                    "kind": "sigmf",
                    "meta_path": meta_p.display().to_string(),
                    "data_path": data_p.display().to_string(),
                    "center_freq_hz": center_hz,
                    "sample_rate_hz": sample_rate,
                    "samples": iq.len(),
                    "bytes": bytes,
                })),
                Err(e) => fail(e),
            }
        }
        other => fail(DeviceError::InvalidInput(format!(
            "Unsupported recording kind '{other}'. Supported: wav, sigmf"
        ))),
    }
}

pub(crate) async fn device_list() -> Value {
    let cfg = import::LegacyConfig::resolve();
    let mock = sdr::effective_mock(cfg_mock_setting(), &cfg).await;
    if mock {
        return json!({
            "success": true, "mock_mode": true,
            "devices": [{ "index": 0, "serial": "MOCK-0001", "mock": true }],
            "message": "Mock SDR active - synthetic IQ drives FFT and waterfall without a dongle.",
        });
    }
    let live = sdr::rtl_tcp_probe(&cfg.rtl_host, cfg.rtl_port).await;
    json!({
        "success": true, "mock_mode": false,
        "devices": if live { vec![json!({ "index": 0, "serial": "rtl-tcp", "host": cfg.rtl_host, "port": cfg.rtl_port })] } else { Vec::new() },
        "available": live,
        "note": "Direct-USB enumeration lands in Phase 3 (rusb); rtl_tcp is the Phase-2 hardware path.",
    })
}

pub(crate) fn cfg_mock_setting() -> import::MockSetting {
    sdr::device()
        .map(|d| d.mock)
        .unwrap_or_else(|_| import::LegacyConfig::resolve().mock)
}

pub(crate) fn device_init(index: u32) -> Value {
    match sdr::device() {
        Ok(mut dev) => {
            dev.device_index = index;
            let info = sdr::device_info_json(&dev, true, dev.mock == import::MockSetting::Enabled);
            json!({ "success": true, "message": "Device initialized", "device": info })
        }
        Err(e) => fail(e),
    }
}

pub(crate) fn device_status() -> Value {
    match sdr::device() {
        Ok(dev) => {
            let info = sdr::device_info_json(&dev, true, dev.mock == import::MockSetting::Enabled);
            json!({ "success": true, "device": info, "mock_setting": dev.mock.as_str() })
        }
        Err(e) => fail(e),
    }
}

pub(crate) async fn device_health() -> Value {
    let cfg = import::LegacyConfig::resolve();
    let rtl = sdr::rtl_tcp_probe(&cfg.rtl_host, cfg.rtl_port).await;
    let sidecar_cfg = sdr::GnuradioCfg::resolve(None, None, None);
    let sidecar = sdr::GnuradioClient::new(&sidecar_cfg).is_reachable().await;
    json!({
        "success": true,
        "rtl_tcp": { "reachable": rtl, "host": cfg.rtl_host, "port": cfg.rtl_port },
        "gnuradio_sidecar": { "reachable": sidecar, "service_url": sidecar_cfg.service_url },
    })
}

pub(crate) async fn device_mock_mode(enabled: Option<bool>) -> Value {
    if let Ok(mut dev) = sdr::device() {
        if let Some(on) = enabled {
            dev.mock = if on {
                import::MockSetting::Enabled
            } else {
                import::MockSetting::Disabled
            };
        }
    }
    let cfg = import::LegacyConfig::resolve();
    let setting = sdr::device().map(|d| d.mock).unwrap_or(cfg.mock);
    let active = sdr::effective_mock(setting, &cfg).await;
    json!({
        "success": true,
        "mock_setting": setting.as_str(),
        "mock_active": active,
        "env_hint": "Set SDR_MCP_MOCK=enable|disable|auto for startup default",
    })
}

pub(crate) async fn device_scan(start_mhz: f64, end_mhz: f64, step_mhz: f64) -> Value {
    let front = sdr::device()
        .map(|dev| dev.front)
        .unwrap_or(sdr::FrontEnd::Rtl);
    let freqs = match sdr::scan_plan_in(
        start_mhz,
        end_mhz,
        step_mhz,
        front.min_mhz(),
        front.max_mhz(),
    ) {
        Ok(f) => f,
        Err(e) => return fail(e),
    };
    let cfg = import::LegacyConfig::resolve();
    let dev_snapshot = sdr::device().ok().map(|d| d.clone());
    let setting = dev_snapshot.as_ref().map(|d| d.mock).unwrap_or(cfg.mock);
    let use_mock = sdr::effective_mock(setting, &cfg).await;
    let sample_rate = dev_snapshot
        .as_ref()
        .map(|d| d.sample_rate)
        .unwrap_or(sdr::DEFAULT_SAMPLE_RATE);
    let gain = dev_snapshot
        .as_ref()
        .map(|d| d.gain.clone())
        .unwrap_or(sdr::Gain::Auto);
    let ppm = dev_snapshot
        .as_ref()
        .map(|d| d.freq_correction_ppm)
        .unwrap_or(sdr::DEFAULT_FREQ_CORRECTION_PPM);

    let mut results = Vec::with_capacity(freqs.len());
    for freq in &freqs {
        if front == sdr::FrontEnd::Rsp1b {
            match rsp_tcp::capture_iq(
                "127.0.0.1",
                rsp_tcp::DEFAULT_PORT,
                freq * 1e6,
                &gain,
                sdr::FFT_SIZE * 2,
            )
            .await
            {
                Ok((hdr, samples)) => {
                    let (_, power) = sdr::compute_spectrum(&samples, hdr.sample_rate_hz as f64);
                    let peak = power.iter().fold(f64::NEG_INFINITY, |a, b| a.max(*b));
                    results.push(
                        json!({ "frequency_mhz": freq, "peak_db": (peak * 10.0).round() / 10.0 }),
                    );
                }
                Err(e) => return fail(e),
            }
        } else if use_mock {
            if let Ok(mut gen) = sdr::mock_iq() {
                let samples = gen.generate(sdr::FFT_SIZE * 2);
                let (_, power) = sdr::compute_spectrum(&samples, sample_rate);
                let peak = power.iter().fold(f64::NEG_INFINITY, |a, b| a.max(*b));
                results.push(
                    json!({ "frequency_mhz": freq, "peak_db": (peak * 10.0).round() / 10.0 }),
                );
            }
            tokio::time::sleep(sdr::SCAN_DWELL).await;
        } else {
            match rtl_tcp::capture_iq(
                &cfg.rtl_host,
                cfg.rtl_port,
                freq * 1e6,
                sample_rate,
                &gain,
                ppm,
                sdr::FFT_SIZE * 2,
            )
            .await
            {
                Ok((_, samples)) => {
                    let (_, power) = sdr::compute_spectrum(&samples, sample_rate);
                    let peak = power.iter().fold(f64::NEG_INFINITY, |a, b| a.max(*b));
                    results.push(
                        json!({ "frequency_mhz": freq, "peak_db": (peak * 10.0).round() / 10.0 }),
                    );
                }
                Err(e) => return fail(e),
            }
        }
    }
    json!({
        "success": true,
        "status": "scan_complete",
        "scan_parameters": { "start_mhz": start_mhz, "end_mhz": end_mhz, "step_mhz": step_mhz, "steps": freqs.len() },
        "scan_results": results,
        "source": if front == sdr::FrontEnd::Rsp1b {
            "rsp1b"
        } else if use_mock {
            "synthetic_iq"
        } else {
            "rtl_tcp"
        },
    })
}

pub(crate) async fn spectrum_get() -> Value {
    let cfg = import::LegacyConfig::resolve();
    let dev_snapshot = sdr::device().ok().map(|d| d.clone());
    let setting = dev_snapshot.as_ref().map(|d| d.mock).unwrap_or(cfg.mock);
    let use_mock = sdr::effective_mock(setting, &cfg).await;
    let sample_rate = dev_snapshot
        .as_ref()
        .map(|d| d.sample_rate)
        .unwrap_or(sdr::DEFAULT_SAMPLE_RATE);

    let front = dev_snapshot
        .as_ref()
        .map(|d| d.front)
        .unwrap_or(sdr::FrontEnd::Rtl);
    let (samples, source, tuner, rate) = if front == sdr::FrontEnd::Rsp1b {
        let center_hz = dev_snapshot
            .as_ref()
            .map(|d| d.center_freq_hz)
            .unwrap_or(sdr::DEFAULT_CENTER_FREQ_HZ);
        let gain = dev_snapshot
            .as_ref()
            .map(|d| d.gain.clone())
            .unwrap_or(sdr::Gain::Auto);
        match rsp_tcp::capture_iq(
            "127.0.0.1",
            rsp_tcp::DEFAULT_PORT,
            center_hz,
            &gain,
            sdr::FFT_SIZE * 2,
        )
        .await
        {
            Ok((hdr, samples)) => (samples, "rsp1b", Some("RSP1B"), hdr.sample_rate_hz as f64),
            Err(e) => return fail(e),
        }
    } else if use_mock {
        let samples = match sdr::mock_iq() {
            Ok(mut gen) => gen.generate(sdr::FFT_SIZE * 2),
            Err(e) => return fail(e),
        };
        (samples, "synthetic_iq", None, sample_rate)
    } else {
        let center_hz = dev_snapshot
            .as_ref()
            .map(|d| d.center_freq_hz)
            .unwrap_or(sdr::DEFAULT_CENTER_FREQ_HZ);
        let gain = dev_snapshot
            .as_ref()
            .map(|d| d.gain.clone())
            .unwrap_or(sdr::Gain::Auto);
        let ppm = dev_snapshot
            .as_ref()
            .map(|d| d.freq_correction_ppm)
            .unwrap_or(sdr::DEFAULT_FREQ_CORRECTION_PPM);
        match rtl_tcp::capture_iq(
            &cfg.rtl_host,
            cfg.rtl_port,
            center_hz,
            sample_rate,
            &gain,
            ppm,
            sdr::FFT_SIZE * 2,
        )
        .await
        {
            Ok((hdr, samples)) => (samples, "rtl_tcp", Some(hdr.tuner_name()), sample_rate),
            Err(e) => return fail(e),
        }
    };

    let (freqs, power) = sdr::compute_spectrum(&samples, rate);
    if let Ok(mut wf) = sdr::waterfall() {
        wf.push(power.clone());
    }
    json!({
        "success": true,
        "frequencies": freqs,
        "spectrum": power,
        "source": source,
        "tuner": tuner,
    })
}
