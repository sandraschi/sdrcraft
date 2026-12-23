#![forbid(unsafe_code)]
//! L1 `sdrcraft-core`: SDR domain drivers + universal [`Command::dispatch`] bus.
//!
//! Phase-2: full 1:1 operation table from `docs/CONVERSION_DOSSIER.md` §3.
//! Device/spectrum/stations/online/gnuradio are real; direct-USB capture,
//! WebSocket streaming and audio relay are typed `Unsupported` with the
//! Phase-3 crate named (no silent stubs - the error says what and when).

pub mod audio;
pub mod bookmarks;
pub mod bridge;
pub mod creds;
pub mod decode;
pub mod dsp;
pub mod error;
mod handlers;
pub mod import;
pub mod llm;
pub mod online;
pub mod recorder;
pub mod rsp_tcp;
pub mod rtl_tcp;
pub mod sdr;
pub mod skills;
pub mod stations;
pub mod ws;

use error::DeviceError;
use handlers::*;
use serde_json::{json, Value};

/// Universal command bus: every CLI subcommand, MCP tool and (from Phase 4)
/// L3 `egui` button funnels through [`dispatch`]. Variants mirror the legacy
/// portmanteau `operation` strings 1:1 (see `docs/CONVERSION_DOSSIER.md`).
#[derive(Debug, Clone)]
pub enum Command {
    // -- device (sdr_device) --
    DeviceList,
    DeviceInit {
        index: u32,
    },
    DeviceStatus,
    DeviceHealth,
    DeviceSetFreq {
        mhz: f64,
    },
    DeviceSetGain {
        gain: String,
    },
    DeviceTunePreset {
        name: String,
    },
    DeviceScan {
        start_mhz: f64,
        end_mhz: f64,
        step_mhz: f64,
    },
    DeviceMockMode {
        enabled: Option<bool>,
    },
    // -- spectrum (sdr_spectrum) --
    SpectrumGet,
    SpectrumWaterfall,
    SpectrumWsStart {
        host: String,
        port: u16,
    },
    SpectrumWsStop,
    SpectrumWsStatus,
    SpectrumAudioStart {
        mode: String,
    },
    SpectrumAudioStop,
    SpectrumAudioStatus,
    // -- stations (sdr_stations) --
    StationsSearch {
        query: String,
        band: Option<String>,
        country: Option<String>,
    },
    StationsByBand {
        band: String,
    },
    StationsByCountry {
        country: String,
    },
    StationsSchedule {
        callsign: String,
        day: Option<String>,
    },
    StationsStats,
    // -- online (sdr_online) --
    OnlineSearch {
        query: String,
        country: Option<String>,
        language: Option<String>,
        tag: Option<String>,
        limit: u32,
    },
    OnlineSignalId {
        query: String,
    },
    // -- gnuradio (sdr_gnuradio) --
    GnuradioHealth,
    GnuradioStatus,
    GnuradioStart {
        mhz: f64,
        mode: String,
        source: String,
        host: Option<String>,
        port: Option<u16>,
        gain: f64,
    },
    GnuradioStop,
    GnuradioDevices {
        source: String,
    },
    // -- fleet kernel --
    Status,
    BridgeEvent {
        title: String,
        summary: Option<String>,
        urgency: Option<f64>,
    },
    BridgeSpeak {
        text: String,
    },
    BridgeWebhook {
        url: String,
        title: String,
        summary: Option<String>,
    },
    LlmChat {
        provider: Option<String>,
        model: Option<String>,
        prompt: String,
    },
    LlmModels {
        provider: Option<String>,
    },
    /// Morse, RTTY, and APRS on practice tapes. Not a live copy of the air.
    DecodeCopy,
    /// Encode and decode arbitrary text through Morse, RTTY, or AX.25 APRS.
    DecodeText {
        mode: String,
        text: String,
    },
    /// `rtl` or `rsp1b`. The RSP1B path talks to the local helper on port 1235.
    DeviceSetFront {
        name: String,
    },
    /// Query or update DSP demodulator mode, squelch dBFS, and AGC speed.
    DspConfig {
        mode: Option<String>,
        squelch_db: Option<f32>,
        agc: Option<String>,
    },
    /// Save a WAV audio snapshot or SigMF (`cf32_le`) IQ capture to the recordings folder.
    RecordSnapshot {
        kind: String,
    },
    /// Decode live demodulated audio from the bounded PCM tap (`live: true`).
    DecodeLive {
        mode: String,
        tone_hz: Option<f64>,
    },
    /// Load a recorded SigMF `.sigmf-meta` + `.sigmf-data` capture into the spectrum view.
    LoadSigmf {
        path: String,
    },
    /// Query or update SDRplay RSP1B front-end controls (notches, Bias-T, IF bandwidth).
    RspControls {
        rf_notch: Option<bool>,
        dab_notch: Option<bool>,
        bias_t: Option<bool>,
        bandwidth_khz: Option<u32>,
    },
    /// List saved WAV and SigMF recordings inside the app recordings folder.
    ListRecordings,
    /// List user frequency bookmarks from `bookmarks.json`.
    BookmarksList,
    /// Save a frequency bookmark (name, freq_mhz, mode, optional notes).
    BookmarkAdd {
        name: String,
        freq_mhz: f64,
        mode: String,
        notes: Option<String>,
    },
    /// Delete a frequency bookmark by id.
    BookmarkDelete {
        id: String,
    },
    /// List bundled Agent Skills or read one skill body by name.
    SkillRead {
        name: Option<String>,
    },
    /// Export saved user bookmarks to CSV in the app exports directory.
    BookmarksExport,
}

pub(crate) fn ok(data: Value) -> Value {
    data
}

pub(crate) fn fail(e: DeviceError) -> Value {
    let kind = match &e {
        DeviceError::Timeout(_) => "timeout",
        DeviceError::Protocol(_) => "protocol",
        DeviceError::Offline(_) => "offline",
        DeviceError::InvalidInput(_) => "invalid_input",
        DeviceError::Auth(_) => "auth",
        DeviceError::Unsupported(_) => "unsupported",
    };
    json!({ "success": false, "status": "error", "kind": kind, "error": e.to_string() })
}

/// Execute one [`Command`] and return its JSON payload. Domain failures are
/// values (`success: false`), never panics.
pub async fn dispatch(cmd: Command) -> Value {
    match cmd {
        Command::Status => ok(json!({
            "success": true,
            "service": "sdrcraft-mcp",
            "stage": "phase-2 L1 domain core",
            "message": "sdrcraft-core alive",
        })),
        Command::DeviceList => ok(device_list().await),
        Command::DeviceInit { index } => ok(device_init(index)),
        Command::DeviceStatus => ok(device_status()),
        Command::DeviceHealth => ok(device_health().await),
        Command::DeviceSetFreq { mhz } => {
            let front = sdr::device()
                .map(|dev| dev.front)
                .unwrap_or(sdr::FrontEnd::Rtl);
            match sdr::validate_frequency_for(front, mhz) {
                Ok(v) => {
                    if let Ok(mut dev) = sdr::device() {
                        dev.center_freq_hz = v * 1e6;
                        let path = match front {
                        sdr::FrontEnd::Rsp1b => " RSP1B.",
                        sdr::FrontEnd::Rtl if v < 24.0 => {
                            " RTL-SDR Blog v4 direct sampling. A plain R820T2 stick still starts at 24 MHz."
                        }
                        sdr::FrontEnd::Rtl => "",
                    };
                        let info = sdr::device_info_json(
                            &dev,
                            true,
                            dev.mock == import::MockSetting::Enabled,
                        );
                        ok(
                            json!({ "success": true, "message": format!("Frequency set to {v:.3} MHz.{path}"), "device": info }),
                        )
                    } else {
                        fail(DeviceError::Protocol(
                            "device state lock poisoned".to_string(),
                        ))
                    }
                }
                Err(e) => fail(e),
            }
        }
        Command::DeviceSetFront { name } => match sdr::FrontEnd::parse(&name) {
            Ok(front) => {
                if let Ok(mut dev) = sdr::device() {
                    dev.front = front;
                    if front == sdr::FrontEnd::Rsp1b {
                        dev.sample_rate = rsp_tcp::SAMPLE_RATE_HZ as f64;
                    }
                    ok(json!({
                        "success": true,
                        "front": front.as_str(),
                        "message": match front {
                            sdr::FrontEnd::Rsp1b => "Front end is the RSP1B. Spectrum and audio read 127.0.0.1:1235. Tune from 0.001 MHz.",
                            sdr::FrontEnd::Rtl => "Front end is the RTL stick.",
                        },
                    }))
                } else {
                    fail(DeviceError::Protocol(
                        "device state lock poisoned".to_string(),
                    ))
                }
            }
            Err(e) => fail(e),
        },
        Command::DeviceSetGain { gain } => match sdr::Gain::parse(&gain) {
            Ok(parsed) => {
                if let Ok(mut dev) = sdr::device() {
                    dev.gain = parsed.clone();
                    ok(
                        json!({ "success": true, "gain": parsed.as_str(), "message": format!("Gain set to {}", parsed.as_str()) }),
                    )
                } else {
                    fail(DeviceError::Protocol(
                        "device state lock poisoned".to_string(),
                    ))
                }
            }
            Err(e) => fail(e),
        },
        Command::DeviceTunePreset { name } => match sdr::resolve_preset(&name) {
            Ok((display, freq_hz, note)) => {
                if let Ok(mut dev) = sdr::device() {
                    dev.center_freq_hz = freq_hz;
                }
                let front_end = if freq_hz >= 24_000_000.0 {
                    "r820t2"
                } else if freq_hz >= 500_000.0 {
                    "rtl_blog_v4"
                } else {
                    "hf_receiver"
                };
                ok(
                    json!({ "success": true, "preset": display, "frequency_mhz": freq_hz / 1e6, "note": note, "front_end": front_end }),
                )
            }
            Err(e) => fail(e),
        },
        Command::DeviceScan {
            start_mhz,
            end_mhz,
            step_mhz,
        } => ok(device_scan(start_mhz, end_mhz, step_mhz).await),
        Command::DeviceMockMode { enabled } => ok(device_mock_mode(enabled).await),
        Command::SpectrumGet => ok(spectrum_get().await),
        Command::SpectrumWaterfall => match sdr::waterfall() {
            Ok(wf) => {
                ok(json!({ "success": true, "waterfall": wf.lines(), "lines": wf.lines().len() }))
            }
            Err(e) => fail(e),
        },
        Command::SpectrumWsStart { host, port } => match ws::start(host, port).await {
            Ok(v) => ok(v),
            Err(e) => fail(e),
        },
        Command::SpectrumWsStop => match ws::stop() {
            Ok(v) => ok(v),
            Err(e) => fail(e),
        },
        Command::SpectrumWsStatus => ok(ws::status()),
        Command::SpectrumAudioStart { mode } => match audio::start(&mode) {
            Ok(v) => ok(v),
            Err(e) => fail(e),
        },
        Command::SpectrumAudioStop => match audio::stop() {
            Ok(v) => ok(v),
            Err(e) => fail(e),
        },
        Command::SpectrumAudioStatus => ok(audio::status()),
        Command::StationsSearch {
            query,
            band,
            country,
        } => {
            let parsed_band = band.as_deref().and_then(stations::Band::parse);
            if band.is_some() && parsed_band.is_none() {
                return fail(DeviceError::InvalidInput(format!(
                    "Unknown band '{}'. Valid: LW, MW, SW, VHF, UHF",
                    band.unwrap_or_default()
                )));
            }
            let hits = stations::search(&query, parsed_band, country.as_deref());
            ok(json!({
                "success": true,
                "status": if hits.is_empty() { "no_results" } else { "found" },
                "total_results": hits.len(),
                "stations": hits.iter().map(|s| stations::station_json(s)).collect::<Vec<_>>(),
            }))
        }
        Command::StationsByBand { band } => match stations::Band::parse(&band) {
            Some(b) => {
                let hits = stations::by_band(b);
                ok(json!({
                    "success": true,
                    "status": if hits.is_empty() { "no_stations" } else { "success" },
                    "band": b.as_str(),
                    "range": b.range(),
                    "total_stations": hits.len(),
                    "stations": hits.iter().map(|s| stations::station_json(s)).collect::<Vec<_>>(),
                }))
            }
            None => fail(DeviceError::InvalidInput(format!(
                "'{band}' is not a valid band. Available bands: LW, MW, SW, VHF, UHF"
            ))),
        },
        Command::StationsByCountry { country } => {
            let hits = stations::by_country(&country);
            ok(json!({
                "success": true,
                "status": if hits.is_empty() { "no_stations" } else { "success" },
                "country": country,
                "total_stations": hits.len(),
                "stations": hits.iter().map(|s| stations::station_json(s)).collect::<Vec<_>>(),
            }))
        }
        Command::StationsSchedule { callsign, day } => {
            let Some(station) = stations::lookup_callsign(callsign.trim()) else {
                return fail(DeviceError::InvalidInput(format!(
                    "Station '{callsign}' not found in database"
                )));
            };
            let sched = stations::schedule(callsign.trim(), day.as_deref());
            let current = stations::current_program_now(callsign.trim());
            ok(json!({
                "success": true,
                "station": stations::station_json(station),
                "current_program": current.map(|p| p.name),
                "programs": sched.iter().map(|p| json!({
                    "name": p.name, "description": p.description,
                    "start": format!("{:02}:{:02}", p.start.0, p.start.1),
                    "end": format!("{:02}:{:02}", p.end.0, p.end.1),
                    "days": p.days, "language": p.language,
                })).collect::<Vec<_>>(),
            }))
        }
        Command::StationsStats => ok(stations::stats_json()),
        Command::OnlineSearch {
            query,
            country,
            language,
            tag,
            limit,
        } => {
            match online::search_radio_browser(
                &query,
                limit,
                "name",
                country.as_deref(),
                language.as_deref(),
                tag.as_deref(),
            )
            .await
            {
                Ok(hits) => ok(json!({
                    "success": true,
                    "total_results": hits.len(),
                    "stations": hits.iter().map(online::station_json).collect::<Vec<_>>(),
                })),
                Err(e) => fail(e),
            }
        }
        Command::OnlineSignalId { query } => match online::get_signal_info(&query).await {
            Ok(info) => ok(json!({ "success": true, "signal": info })),
            Err(e) => fail(e),
        },
        Command::GnuradioHealth => {
            let cfg = sdr::GnuradioCfg::resolve(None, None, None);
            let client = sdr::GnuradioClient::new(&cfg);
            ok(json!({
                "success": true,
                "reachable": client.is_reachable().await,
                "service_url": cfg.service_url,
            }))
        }
        Command::GnuradioStatus => {
            let cfg = sdr::GnuradioCfg::resolve(None, None, None);
            let client = sdr::GnuradioClient::new(&cfg);
            match client.status().await {
                Ok(demod) => ok(json!({ "success": true, "demod": demod })),
                Err(e) => fail(e),
            }
        }
        Command::GnuradioStart {
            mhz,
            mode,
            source,
            host,
            port,
            gain,
        } => {
            let cfg = sdr::GnuradioCfg::resolve(None, None, None);
            let client = sdr::GnuradioClient::new(&cfg);
            match client
                .start_demod(&mode, &source, mhz, host, port, gain)
                .await
            {
                Ok(result) => ok(json!({ "success": true, "result": result })),
                Err(e) => fail(e),
            }
        }
        Command::GnuradioStop => {
            let cfg = sdr::GnuradioCfg::resolve(None, None, None);
            let client = sdr::GnuradioClient::new(&cfg);
            match client.stop_demod().await {
                Ok(result) => ok(json!({ "success": true, "result": result })),
                Err(e) => fail(e),
            }
        }
        Command::GnuradioDevices { source } => {
            let _ = source;
            let cfg = sdr::GnuradioCfg::resolve(None, None, None);
            let client = sdr::GnuradioClient::new(&cfg);
            match client.devices().await {
                Ok(devices) => ok(json!({ "success": true, "devices": devices })),
                Err(e) => fail(e),
            }
        }
        Command::BridgeEvent {
            title,
            summary,
            urgency,
        } => match bridge::aiwatcher_event(None, &title, summary, urgency).await {
            Ok(v) => ok(v),
            Err(e) => fail(e),
        },
        Command::BridgeSpeak { text } => match bridge::speak(None, &text, None).await {
            Ok(v) => ok(v),
            Err(e) => fail(e),
        },
        Command::BridgeWebhook {
            url,
            title,
            summary,
        } => match bridge::webhook(&url, &title, summary).await {
            Ok(v) => ok(v),
            Err(e) => fail(e),
        },
        Command::LlmChat {
            provider,
            model,
            prompt,
        } => {
            use llm::ChatMessage;
            match llm::chat(provider, None, model, None, vec![ChatMessage::user(prompt)]).await {
                Ok(reply) => ok(json!({ "success": true, "reply": reply })),
                Err(e) => fail(e),
            }
        }
        Command::LlmModels { provider } => match llm::models(provider, None, None).await {
            Ok(models) => ok(json!({ "success": true, "models": models })),
            Err(e) => fail(e),
        },
        Command::DecodeCopy => {
            let (morse, rtty, aprs) = decode::copy_tapes();
            ok(json!({
                "success": true,
                "live": false,
                "reason": "Practice tapes inside the program. The stick's samples are not in the window, so nothing on the air was copied.",
                "morse": morse,
                "rtty": rtty,
                "aprs": aprs,
            }))
        }
        Command::DecodeText { mode, text } => {
            let clean = text.trim();
            if clean.is_empty() {
                return fail(DeviceError::InvalidInput(
                    "text is required for decode_text".to_string(),
                ));
            }
            match mode.trim().to_ascii_lowercase().as_str() {
                "morse" | "cw" => {
                    let env = decode::encode_morse(clean, 2_000.0, 20.0);
                    match decode::decode_morse_envelope(&env) {
                        Ok(decoded) => ok(json!({
                            "success": true, "mode": "morse", "input": clean,
                            "decoded": decoded, "samples": env.len(), "live": false
                        })),
                        Err(e) => fail(DeviceError::Protocol(e)),
                    }
                }
                "rtty" | "baudot" => {
                    let bits = decode::encode_rtty_bits(clean);
                    match decode::decode_rtty_bits(&bits) {
                        Ok(decoded) => ok(json!({
                            "success": true, "mode": "rtty", "input": clean,
                            "decoded": decoded, "bits": bits.len(), "live": false
                        })),
                        Err(e) => fail(DeviceError::Protocol(e)),
                    }
                }
                "aprs" | "ax25" => {
                    let frame = decode::encode_ax25("SDR", "APRS", clean);
                    match decode::decode_ax25(&frame) {
                        Ok(decoded) => ok(json!({
                            "success": true, "mode": "aprs", "input": clean,
                            "decoded": decoded, "bytes": frame.len(), "live": false
                        })),
                        Err(e) => fail(DeviceError::Protocol(e)),
                    }
                }
                other => fail(DeviceError::InvalidInput(format!(
                    "Unsupported decode mode '{other}'. Supported: morse, rtty, aprs"
                ))),
            }
        }
        Command::DspConfig {
            mode,
            squelch_db,
            agc,
        } => match dsp::update_config(mode.as_deref(), squelch_db, agc.as_deref()) {
            Ok(cfg) => ok(json!({ "success": true, "dsp": cfg.to_json() })),
            Err(e) => fail(e),
        },
        Command::RecordSnapshot { kind } => record_snapshot(&kind).await,
        Command::DecodeLive { mode, tone_hz } => decode_live(&mode, tone_hz),
        Command::LoadSigmf { path } => load_sigmf_spectrum(&path),
        Command::RspControls {
            rf_notch,
            dab_notch,
            bias_t,
            bandwidth_khz,
        } => match rsp_tcp::update_controls(rf_notch, dab_notch, bias_t, bandwidth_khz) {
            Ok(c) => {
                let delivered =
                    rsp_tcp::push_controls_if_running("127.0.0.1", rsp_tcp::DEFAULT_PORT, c).await;
                ok(json!({
                    "success": true,
                    "delivered_to_helper": delivered,
                    "rsp_controls": {
                        "rf_notch": c.rf_notch,
                        "dab_notch": c.dab_notch,
                        "bias_t": c.bias_t,
                        "bandwidth_khz": c.bandwidth_khz,
                    }
                }))
            }
            Err(e) => fail(e),
        },
        Command::ListRecordings => {
            let dir = recorder::default_recordings_dir();
            let items = recorder::list_recordings(&dir);
            ok(json!({
                "success": true,
                "directory": dir.display().to_string(),
                "count": items.len(),
                "recordings": items,
            }))
        }
        Command::BookmarksList => ok(bookmarks::list_json(&bookmarks::default_bookmarks_path())),
        Command::BookmarkAdd {
            name,
            freq_mhz,
            mode,
            notes,
        } => {
            let path = bookmarks::default_bookmarks_path();
            match bookmarks::add_bookmark(&path, &name, freq_mhz, &mode, notes.as_deref()) {
                Ok(item) => ok(json!({
                    "success": true,
                    "bookmark": item,
                    "bookmarks": bookmarks::load_bookmarks(&path),
                })),
                Err(e) => fail(e),
            }
        }
        Command::BookmarkDelete { id } => {
            let path = bookmarks::default_bookmarks_path();
            match bookmarks::delete_bookmark(&path, &id) {
                Ok(removed) => ok(json!({
                    "success": true,
                    "removed": removed,
                    "id": id,
                    "bookmarks": bookmarks::load_bookmarks(&path),
                })),
                Err(e) => fail(e),
            }
        }
        Command::SkillRead { name } => {
            match name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                None => ok(skills::list_json()),
                Some(n) => match skills::find_by_name(n) {
                    Some(skill) => ok(json!({
                        "success": true,
                        "name": skill.name,
                        "uri": skill.uri,
                        "description": skill.description,
                        "content": skill.content,
                    })),
                    None => fail(DeviceError::InvalidInput(format!(
                    "Unknown skill '{n}'. Call sdr.skill_read without name to list bundled skills."
                ))),
                },
            }
        }
        Command::BookmarksExport => {
            let path = bookmarks::default_bookmarks_path();
            match bookmarks::export_csv(&path) {
                Ok((out, count)) => ok(json!({
                    "success": true,
                    "path": out.display().to_string(),
                    "count": count,
                })),
                Err(e) => fail(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_future_is_send() {
        fn assert_send<T: Send>(_: T) {}
        assert_send(dispatch(Command::Status));
    }

    #[tokio::test]
    async fn status_payload_is_success() {
        let value = dispatch(Command::Status).await;
        assert_eq!(value.get("success").and_then(Value::as_bool), Some(true));
    }

    #[tokio::test]
    async fn invalid_freq_is_typed_error() {
        let value = dispatch(Command::DeviceSetFreq { mhz: 0.1 }).await;
        assert_eq!(value.get("success").and_then(Value::as_bool), Some(false));
        assert_eq!(
            value.get("kind").and_then(Value::as_str),
            Some("invalid_input")
        );
    }

    #[tokio::test]
    async fn medium_wave_tunes_and_tapes_decode() {
        let tuned = dispatch(Command::DeviceSetFreq { mhz: 0.909 }).await;
        assert_eq!(tuned.get("success").and_then(Value::as_bool), Some(true));
        let copied = dispatch(Command::DecodeCopy).await;
        assert_eq!(copied.get("live").and_then(Value::as_bool), Some(false));
        assert_eq!(
            copied.get("morse").and_then(Value::as_str),
            Some("CQ DE SDR")
        );
        assert_eq!(copied.get("rtty").and_then(Value::as_str), Some("SDR"));
        assert_eq!(
            copied.get("aprs").and_then(Value::as_str),
            Some("SDR>APRS:>hi")
        );
        let custom = dispatch(Command::DecodeText {
            mode: "morse".to_string(),
            text: "TEST 73".to_string(),
        })
        .await;
        assert_eq!(custom.get("success").and_then(Value::as_bool), Some(true));
        assert_eq!(
            custom.get("decoded").and_then(Value::as_str),
            Some("TEST 73")
        );
    }

    #[tokio::test]
    async fn preset_and_band_queries_work_offline() {
        let tune = dispatch(Command::DeviceTunePreset {
            name: "BBC LW".to_string(),
        })
        .await;
        assert_eq!(tune.get("success").and_then(Value::as_bool), Some(true));
        let band = dispatch(Command::StationsByBand {
            band: "LW".to_string(),
        })
        .await;
        assert_eq!(band.get("total_stations").and_then(Value::as_u64), Some(4));
        let bad = dispatch(Command::StationsByBand {
            band: "FM".to_string(),
        })
        .await;
        assert_eq!(bad.get("success").and_then(Value::as_bool), Some(false));
    }

    #[tokio::test]
    async fn ws_and_audio_status_work() {
        let ws_val = dispatch(Command::SpectrumWsStatus).await;
        assert_eq!(ws_val.get("success").and_then(Value::as_bool), Some(true));
        let audio_val = dispatch(Command::SpectrumAudioStatus).await;
        assert_eq!(
            audio_val.get("success").and_then(Value::as_bool),
            Some(true)
        );
    }
}
