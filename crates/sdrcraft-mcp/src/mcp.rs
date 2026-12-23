//! MCP 2026-07-28 stdio JSON-RPC server, tool catalog, and dual-aliased dispatcher.

use crate::{assist_payload, hint_payload};
use sdrcraft_core::{dispatch, Command};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn schema(props: &[(&str, &str)], required: &[&str]) -> Value {
    let mut properties = serde_json::Map::new();
    for (name, kind) in props {
        properties.insert((*name).to_string(), json!({ "type": kind }));
    }
    json!({ "type": "object", "properties": properties, "required": required })
}

fn tool(name: &str, description: &str, props: &[(&str, &str)], required: &[&str]) -> Value {
    json!({ "name": name, "description": description, "inputSchema": schema(props, required) })
}

/// Full catalog: 35 ArtCraft tools + 5 legacy portmanteau aliases = 40.
pub(crate) fn tools_list() -> Value {
    json!([
        // -- device (9) --
        tool("sdr.list_devices", "List RTL-SDR devices (Demo MOCK-0001 when no dongle). Legacy: sdr_device(operation=\"list\").", &[], &[]),
        tool("sdr.init_device", "Initialize device by index.", &[("index", "integer")], &[]),
        tool("sdr.device_status", "Current center freq, gain, mock setting. Legacy: sdr_device(operation=\"status\").", &[], &[]),
        tool("sdr.device_health", "RTL-SDR + GNU Radio sidecar reachability. Legacy: sdr_device(operation=\"health\").", &[], &[]),
        tool("sdr.set_frequency", "Retune center frequency (0.5-1766 MHz). Under 24 MHz needs an RTL-SDR Blog v4. Longwave under 0.5 MHz is rejected.", &[("mhz", "number")], &["mhz"]),
        tool("sdr.set_gain", "Gain 'auto' or 0-49.6 dB.", &[("gain", "string")], &[]),
        tool("sdr.tune_preset", "Tune by callsign, name fragment, or LW preset key.", &[("name", "string")], &["name"]),
        tool("sdr.scan", "Sweep start-end MHz in step MHz (max 100 steps).", &[("start_mhz", "number"), ("end_mhz", "number"), ("step_mhz", "number")], &["start_mhz", "end_mhz"]),
        tool("sdr.mock_mode", "Query (omit enabled) or force synthetic IQ on/off.", &[("enabled", "boolean")], &[]),
        // -- spectrum (6) --
        tool("sdr.spectrum", "2048-pt power spectrum in dB (Demo synthetic IQ). Legacy: sdr_spectrum(operation=\"spectrum\").", &[], &[]),
        tool("sdr.waterfall", "100-line waterfall history.", &[], &[]),
        tool("sdr.ws_start", "Start the spectrum WebSocket server.", &[("host", "string"), ("port", "integer")], &[]),
        tool("sdr.ws_stop", "Stop the spectrum WebSocket server.", &[], &[]),
        tool("sdr.ws_status", "WebSocket server state.", &[], &[]),
        tool("sdr.audio_start", "Start cpal audio relay (mode=fm|am).", &[("mode", "string")], &[]),
        tool("sdr.audio_stop", "Stop cpal audio relay.", &[], &[]),
        tool("sdr.audio_status", "FM/AM audio relay state.", &[], &[]),
        // -- stations (5, offline) --
        tool("sdr.stations_search", "Seeded DB search by name/callsign/description/country.", &[("query", "string"), ("band", "string"), ("country", "string")], &[]),
        tool("sdr.stations_by_band", "All seeded stations on LW|MW|SW|VHF|UHF.", &[("band", "string")], &["band"]),
        tool("sdr.stations_by_country", "All seeded stations for a country.", &[("country", "string")], &["country"]),
        tool("sdr.stations_schedule", "Program schedule + current program for a callsign.", &[("callsign", "string"), ("day", "string")], &["callsign"]),
        tool("sdr.stations_stats", "Seeded DB counts.", &[], &[]),
        // -- online (2, network) --
        tool("sdr.online_search", "radio-browser.info search (25k+ stations).", &[("query", "string"), ("country", "string"), ("language", "string"), ("tag", "string"), ("limit", "integer")], &[]),
        tool("sdr.online_signal_id", "Signal Identification Wiki lookup (e.g. FT8).", &[("query", "string")], &["query"]),
        // -- gnuradio (5, network) --
        tool("sdr.gnuradio_health", "Demod sidecar reachability.", &[], &[]),
        tool("sdr.gnuradio_status", "Active demod flowgraph state.", &[], &[]),
        tool("sdr.gnuradio_start", "Start FM/AM/USB/LSB demod at mhz.", &[("mhz", "number"), ("mode", "string"), ("source", "string"), ("host", "string"), ("port", "integer"), ("gain", "number")], &["mhz"]),
        tool("sdr.gnuradio_stop", "Stop the active demod.", &[], &[]),
        tool("sdr.gnuradio_devices", "Sidecar-visible SDR devices.", &[("source", "string")], &[]),
        // -- service + kernel (8) --
        tool("sdr.status", "Liveness probe (no hardware, no network).", &[], &[]),
        tool("bridge.event", "Ingest an event into aiwatcher.", &[("title", "string"), ("summary", "string"), ("urgency", "number")], &["title"]),
        tool("bridge.speak", "Speak text via speech-mcp (max 1000 chars).", &[("text", "string")], &["text"]),
        tool("bridge.webhook", "POST title/summary to an http(s) webhook.", &[("url", "string"), ("title", "string"), ("summary", "string")], &["url", "title"]),
        tool("llm.chat", "One chat turn (Ollama gemma4:12b default).", &[("provider", "string"), ("model", "string"), ("prompt", "string")], &["prompt"]),
        tool("llm.models", "List models on the provider.", &[("provider", "string")], &[]),
        tool("sdr.agentic_assist", "Deterministic runbook for a goal (host sampling executes it). Legacy: sdr_agentic_assist.", &[("goal", "string")], &[]),
        tool("sdr.sampling_hint", "First-tool hint for a topic. Legacy: sdr_sampling_hint.", &[("topic", "string")], &[]),
        tool("sdr.decode_copy", "Copy Morse, RTTY, and APRS practice tapes (live=false; not live air).", &[], &[]),
        tool("sdr.decode_text", "Encode and decode text via Morse, RTTY, or APRS practice modem.", &[("mode", "string"), ("text", "string")], &["text"]),
        tool("sdr.dsp_config", "Query or set DSP demodulator mode (wfm|nfm|am|usb|lsb|cw), squelch_db, and agc (off|fast|medium|slow).", &[("mode", "string"), ("squelch_db", "number"), ("agc", "string")], &[]),
        tool("sdr.record_snapshot", "Save a 16-bit WAV audio snapshot or SigMF cf32_le baseband IQ capture.", &[("kind", "string")], &["kind"]),
        tool("sdr.decode_live", "Decode Morse (CW) directly from the live demodulated PCM audio tap.", &[("mode", "string"), ("tone_hz", "number")], &[]),
        tool("sdr.load_sigmf", "Load a recorded SigMF .sigmf-meta capture and compute its spectrum.", &[("path", "string")], &["path"]),
        tool("sdr.rsp_controls", "Query or update SDRplay RSP1B front-end controls (rf_notch, dab_notch, bias_t, bandwidth_khz).", &[("rf_notch", "boolean"), ("dab_notch", "boolean"), ("bias_t", "boolean"), ("bandwidth_khz", "integer")], &[]),
        tool("sdr.list_recordings", "List saved WAV and SigMF recordings in the app recordings folder.", &[], &[]),
        tool("sdr.bookmarks_list", "List saved user frequency bookmarks.", &[], &[]),
        tool("sdr.bookmark_add", "Save a frequency bookmark (name, freq_mhz, mode, notes).", &[("name", "string"), ("freq_mhz", "number"), ("mode", "string"), ("notes", "string")], &["name", "freq_mhz"]),
        tool("sdr.bookmark_delete", "Delete a user frequency bookmark by id.", &[("id", "string")], &["id"]),
        tool("sdr.skill_read", "List bundled Agent Skills (omit name) or read one skill's SKILL.md body.", &[("name", "string")], &[]),
        tool("sdr.bookmarks_export", "Export saved user frequency bookmarks to CSV.", &[], &[]),
        // -- legacy portmanteau aliases (5) --
        tool("sdr_device", "LEGACY alias: device ops via operation=list|initialize|status|health|set_frequency|set_gain|tune_preset|scan|mock_mode.", &[("operation", "string")], &[]),
        tool("sdr_spectrum", "LEGACY alias: operation=spectrum|waterfall|start_websocket|stop_websocket|websocket_status|audio_status.", &[("operation", "string")], &[]),
        tool("sdr_stations", "LEGACY alias: operation=search|by_band|by_country|schedule|stats.", &[("operation", "string")], &[]),
        tool("sdr_online", "LEGACY alias: operation=search|signal_id.", &[("operation", "string")], &[]),
        tool("sdr_gnuradio", "LEGACY alias: operation=health|status|start|stop|list_devices.", &[("operation", "string")], &[]),
    ])
}

// ---------------------------------------------------------------------------
// Argument helpers: missing required params become isError content,
// never panics, never silent defaults.
// ---------------------------------------------------------------------------

fn get<'a>(args: &'a Value, key: &str) -> Option<&'a Value> {
    args.get(key)
}

fn opt_string(args: &Value, key: &str) -> Option<String> {
    get(args, key).and_then(Value::as_str).map(str::to_string)
}

fn req_string(args: &Value, key: &str, owner: &str) -> Result<String, String> {
    match get(args, key).and_then(Value::as_str) {
        Some(v) if !v.trim().is_empty() => Ok(v.to_string()),
        _ => Err(format!("{key} is required for {owner}")),
    }
}

fn req_f64(args: &Value, key: &str, owner: &str) -> Result<f64, String> {
    match get(args, key).and_then(Value::as_f64) {
        Some(v) => Ok(v),
        None => Err(format!("{key} is required for {owner}")),
    }
}

fn opt_f64(args: &Value, key: &str, default: f64) -> f64 {
    get(args, key).and_then(Value::as_f64).unwrap_or(default)
}

fn opt_u16(args: &Value, key: &str, default: u16) -> u16 {
    get(args, key)
        .and_then(Value::as_u64)
        .and_then(|v| u16::try_from(v).ok())
        .unwrap_or(default)
}

fn opt_u32(args: &Value, key: &str, default: u32) -> u32 {
    get(args, key)
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(default)
}

fn opt_bool(args: &Value, key: &str) -> Option<bool> {
    get(args, key).and_then(Value::as_bool)
}

// ---------------------------------------------------------------------------
// Dual-aliased dispatcher
// ---------------------------------------------------------------------------

/// Map one `tools/call` invocation to [`dispatch`]. Unknown tools and
/// not-yet-ported operations become `isError` content, never a panic and
/// never a protocol-level error (the session stays up).
pub(crate) async fn call_tool(name: &str, args: &Value) -> Value {
    let err = |message: String| json!({ "content": [{ "type": "text", "text": message }], "isError": true });
    // Legacy portmanteau group: sdr_device | sdr_spectrum | sdr_stations |
    // sdr_online | sdr_gnuradio with an `operation` argument.
    if let Some(group) = name.strip_prefix("sdr_") {
        match group {
            "device" | "spectrum" | "stations" | "online" | "gnuradio" => {
                return legacy_dispatch(group, args).await;
            }
            _ => {}
        }
    }
    // ArtCraft forms: dotted `sdr.list_devices` or underscored
    // `sdr_list_devices` (plus bridge.* / llm.* equivalents). Normalize to
    // the dotted form and run the single dispatch table below.
    let (group, action) = match split_tool_name(name) {
        Some(pair) => pair,
        None => {
            return err(format!(
                "unknown tool '{name}'. 35 ArtCraft tools (sdr.*) + 5 legacy aliases (sdr_device, sdr_spectrum, sdr_stations, sdr_online, sdr_gnuradio)"
            ));
        }
    };
    let dotted = format!("{group}.{action}");
    dispatch_named(&dotted, args).await
}

/// Split `sdr.list_devices` / `sdr_list_devices` / `bridge.event` into
/// (group, action). Returns `None` for anything outside the fleet surface.
fn split_tool_name(name: &str) -> Option<(&str, &str)> {
    if let Some(rest) = name.strip_prefix("sdr.") {
        if rest.contains('.') || rest.is_empty() {
            return None;
        }
        return Some(("sdr", rest));
    }
    if let Some(rest) = name.strip_prefix("bridge.") {
        if rest.contains('.') || rest.is_empty() {
            return None;
        }
        return Some(("bridge", rest));
    }
    if let Some(rest) = name.strip_prefix("llm.") {
        if rest.contains('.') || rest.is_empty() {
            return None;
        }
        return Some(("llm", rest));
    }
    // Underscore forms. The five legacy portmanteau names are handled by the
    // caller before this runs; anything else shaped sdr_* is an action.
    if let Some(rest) = name.strip_prefix("sdr_") {
        if rest.contains('.') || rest.is_empty() {
            return None;
        }
        return Some(("sdr", rest));
    }
    if let Some(rest) = name.strip_prefix("bridge_") {
        if rest.contains('.') || rest.is_empty() {
            return None;
        }
        return Some(("bridge", rest));
    }
    if let Some(rest) = name.strip_prefix("llm_") {
        if rest.contains('.') || rest.is_empty() {
            return None;
        }
        return Some(("llm", rest));
    }
    None
}

/// Legacy portmanteau routing: `sdr_device(operation="list")` etc., with the
/// verbatim `valid_operations` arrays on unknown operations.
async fn legacy_dispatch(group: &str, args: &Value) -> Value {
    let err = |message: String| json!({ "content": [{ "type": "text", "text": message }], "isError": true });
    let op = opt_string(args, "operation").unwrap_or_default();
    let op = op.trim().to_ascii_lowercase();
    // Reuse the ArtCraft router by rewriting to the dotted form.
    let (dotted_name, dotted_args) = match group {
        "device" => match op.as_str() {
            "list" => ("sdr.list_devices", args.clone()),
            "initialize" => ("sdr.init_device", args.clone()),
            "status" => ("sdr.device_status", args.clone()),
            "health" => ("sdr.device_health", args.clone()),
            "set_frequency" => (
                "sdr.set_frequency",
                rename_arg(args, "frequency_mhz", "mhz"),
            ),
            "set_gain" => ("sdr.set_gain", args.clone()),
            "tune_preset" => ("sdr.tune_preset", rename_arg(args, "preset_name", "name")),
            "scan" => (
                "sdr.scan",
                rename_args(
                    args,
                    &[
                        ("start_freq", "start_mhz"),
                        ("end_freq", "end_mhz"),
                        ("step_size", "step_mhz"),
                    ],
                ),
            ),
            "mock_mode" => ("sdr.mock_mode", rename_arg(args, "mock_enabled", "enabled")),
            _ => {
                return err(format!(
                    "Unknown operation: {op}. valid_operations: list, initialize, status, health, set_frequency, set_gain, tune_preset, scan, mock_mode"
                ));
            }
        },
        "spectrum" => match op.as_str() {
            "spectrum" => ("sdr.spectrum", args.clone()),
            "waterfall" => ("sdr.waterfall", args.clone()),
            "start_websocket" => ("sdr.ws_start", args.clone()),
            "stop_websocket" => ("sdr.ws_stop", args.clone()),
            "websocket_status" => ("sdr.ws_status", args.clone()),
            "audio_status" => ("sdr.audio_status", args.clone()),
            _ => {
                return err(format!(
                    "Unknown operation: {op}. valid_operations: spectrum, waterfall, start_websocket, stop_websocket, websocket_status, audio_status"
                ));
            }
        },
        "stations" => match op.as_str() {
            "search" => ("sdr.stations_search", args.clone()),
            "by_band" => ("sdr.stations_by_band", args.clone()),
            "by_country" => ("sdr.stations_by_country", args.clone()),
            "schedule" => (
                "sdr.stations_schedule",
                rename_arg(args, "station_callsign", "callsign"),
            ),
            "stats" => ("sdr.stations_stats", args.clone()),
            _ => {
                return err(format!(
                    "Unknown operation: {op}. valid_operations: search, by_band, by_country, schedule, stats"
                ));
            }
        },
        "online" => match op.as_str() {
            "search" => ("sdr.online_search", args.clone()),
            "signal_id" => ("sdr.online_signal_id", args.clone()),
            _ => {
                return err(format!(
                    "Unknown operation: {op}. valid_operations: search, signal_id"
                ));
            }
        },
        "gnuradio" => match op.as_str() {
            "health" => ("sdr.gnuradio_health", args.clone()),
            "status" => ("sdr.gnuradio_status", args.clone()),
            "start" => (
                "sdr.gnuradio_start",
                rename_arg(args, "frequency_mhz", "mhz"),
            ),
            "stop" => ("sdr.gnuradio_stop", args.clone()),
            "list_devices" => ("sdr.gnuradio_devices", args.clone()),
            _ => {
                return err(format!(
                    "Unknown operation: {op}. valid_operations: health, status, start, stop, list_devices"
                ));
            }
        },
        _ => {
            return err(format!("unknown legacy group '{group}'"));
        }
    };
    // Single hop into the shared ArtCraft table (dotted form only).
    dispatch_named(dotted_name, &dotted_args).await
}

/// Single ArtCraft dispatch table (dotted names only), shared by direct
/// calls and the legacy rewrite above - one table, no drift.
async fn dispatch_named(name: &str, args: &Value) -> Value {
    let ok = |payload: Value| {
        let text =
            serde_json::to_string(&payload).unwrap_or_else(|_| "{\"success\":false}".to_string());
        json!({ "content": [{ "type": "text", "text": text }] })
    };
    let err = |message: String| json!({ "content": [{ "type": "text", "text": message }], "isError": true });
    let cmd = match name {
        "sdr.status" => Command::Status,
        "sdr.list_devices" => Command::DeviceList,
        "sdr.init_device" => Command::DeviceInit {
            index: opt_u32(args, "index", 0),
        },
        "sdr.device_status" => Command::DeviceStatus,
        "sdr.device_health" => Command::DeviceHealth,
        "sdr.spectrum" => Command::SpectrumGet,
        "sdr.waterfall" => Command::SpectrumWaterfall,
        "sdr.ws_stop" => Command::SpectrumWsStop,
        "sdr.ws_status" => Command::SpectrumWsStatus,
        "sdr.audio_start" => Command::SpectrumAudioStart {
            mode: opt_string(args, "mode").unwrap_or_else(|| "fm".to_string()),
        },
        "sdr.audio_stop" => Command::SpectrumAudioStop,
        "sdr.audio_status" => Command::SpectrumAudioStatus,
        "sdr.stations_stats" => Command::StationsStats,
        "sdr.gnuradio_health" => Command::GnuradioHealth,
        "sdr.gnuradio_status" => Command::GnuradioStatus,
        "sdr.gnuradio_stop" => Command::GnuradioStop,
        "sdr.decode_copy" => Command::DecodeCopy,
        "sdr.decode_text" => match req_string(args, "text", "decode_text") {
            Ok(text) => Command::DecodeText {
                mode: opt_string(args, "mode").unwrap_or_else(|| "morse".to_string()),
                text,
            },
            Err(message) => return err(message),
        },
        "sdr.dsp_config" => Command::DspConfig {
            mode: opt_string(args, "mode"),
            squelch_db: get(args, "squelch_db")
                .and_then(Value::as_f64)
                .map(|v| v as f32),
            agc: opt_string(args, "agc"),
        },
        "sdr.record_snapshot" => match req_string(args, "kind", "record_snapshot") {
            Ok(kind) => Command::RecordSnapshot { kind },
            Err(message) => return err(message),
        },
        "sdr.decode_live" => Command::DecodeLive {
            mode: opt_string(args, "mode").unwrap_or_else(|| "morse".to_string()),
            tone_hz: get(args, "tone_hz").and_then(Value::as_f64),
        },
        "sdr.load_sigmf" => match req_string(args, "path", "load_sigmf") {
            Ok(path) => Command::LoadSigmf { path },
            Err(message) => return err(message),
        },
        "sdr.rsp_controls" => Command::RspControls {
            rf_notch: get(args, "rf_notch").and_then(Value::as_bool),
            dab_notch: get(args, "dab_notch").and_then(Value::as_bool),
            bias_t: get(args, "bias_t").and_then(Value::as_bool),
            bandwidth_khz: get(args, "bandwidth_khz")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
        },
        "sdr.list_recordings" => Command::ListRecordings,
        "sdr.bookmarks_list" => Command::BookmarksList,
        "sdr.bookmark_add" => {
            let name = match req_string(args, "name", "bookmark_add") {
                Ok(v) => v,
                Err(m) => return err(m),
            };
            let freq_mhz = match req_f64(args, "freq_mhz", "bookmark_add") {
                Ok(v) => v,
                Err(m) => return err(m),
            };
            Command::BookmarkAdd {
                name,
                freq_mhz,
                mode: opt_string(args, "mode").unwrap_or_else(|| "wfm".to_string()),
                notes: opt_string(args, "notes"),
            }
        }
        "sdr.bookmark_delete" => match req_string(args, "id", "bookmark_delete") {
            Ok(id) => Command::BookmarkDelete { id },
            Err(m) => return err(m),
        },
        "sdr.skill_read" => Command::SkillRead {
            name: opt_string(args, "name"),
        },
        "sdr.bookmarks_export" => Command::BookmarksExport,
        "sdr.set_frequency" => match req_f64(args, "mhz", "set_frequency") {
            Ok(mhz) => Command::DeviceSetFreq { mhz },
            Err(message) => return err(message),
        },
        "sdr.set_gain" => Command::DeviceSetGain {
            gain: opt_string(args, "gain").unwrap_or_else(|| "auto".to_string()),
        },
        "sdr.tune_preset" => match req_string(args, "name", "tune_preset") {
            Ok(name) => Command::DeviceTunePreset { name },
            Err(message) => return err(message),
        },
        "sdr.scan" => {
            let start = match req_f64(args, "start_mhz", "scan") {
                Ok(v) => v,
                Err(message) => return err(message),
            };
            let end = match req_f64(args, "end_mhz", "scan") {
                Ok(v) => v,
                Err(message) => return err(message),
            };
            Command::DeviceScan {
                start_mhz: start,
                end_mhz: end,
                step_mhz: opt_f64(args, "step_mhz", 1.0),
            }
        }
        "sdr.mock_mode" => Command::DeviceMockMode {
            enabled: opt_bool(args, "enabled"),
        },
        "sdr.ws_start" => Command::SpectrumWsStart {
            host: opt_string(args, "host").unwrap_or_else(|| "localhost".to_string()),
            port: opt_u16(args, "port", 8765),
        },
        "sdr.stations_search" => Command::StationsSearch {
            query: opt_string(args, "query").unwrap_or_default(),
            band: opt_string(args, "band"),
            country: opt_string(args, "country"),
        },
        "sdr.stations_by_band" => match req_string(args, "band", "by_band") {
            Ok(band) => Command::StationsByBand { band },
            Err(message) => return err(message),
        },
        "sdr.stations_by_country" => match req_string(args, "country", "by_country") {
            Ok(country) => Command::StationsByCountry { country },
            Err(message) => return err(message),
        },
        "sdr.stations_schedule" => match req_string(args, "callsign", "schedule") {
            Ok(callsign) => Command::StationsSchedule {
                callsign,
                day: opt_string(args, "day"),
            },
            Err(message) => return err(message),
        },
        "sdr.online_search" => Command::OnlineSearch {
            query: opt_string(args, "query").unwrap_or_default(),
            country: opt_string(args, "country"),
            language: opt_string(args, "language"),
            tag: opt_string(args, "tag"),
            limit: opt_u32(args, "limit", 25),
        },
        "sdr.online_signal_id" => match req_string(args, "query", "signal_id") {
            Ok(query) => Command::OnlineSignalId { query },
            Err(message) => return err(message),
        },
        "sdr.gnuradio_start" => {
            let mhz = match req_f64(args, "mhz", "gnuradio start") {
                Ok(v) => v,
                Err(message) => return err(message),
            };
            Command::GnuradioStart {
                mhz,
                mode: opt_string(args, "mode").unwrap_or_else(|| "fm".to_string()),
                source: opt_string(args, "source").unwrap_or_else(|| "rtl_tcp".to_string()),
                host: opt_string(args, "host"),
                port: get(args, "port")
                    .and_then(Value::as_u64)
                    .and_then(|v| u16::try_from(v).ok()),
                gain: opt_f64(args, "gain", 20.0),
            }
        }
        "sdr.gnuradio_devices" => Command::GnuradioDevices {
            source: opt_string(args, "source").unwrap_or_else(|| "rtl_tcp".to_string()),
        },
        "sdr.agentic_assist" => {
            return ok(assist_payload(
                &opt_string(args, "goal").unwrap_or_default(),
            ));
        }
        "sdr.sampling_hint" => {
            return ok(hint_payload(&opt_string(args, "topic").unwrap_or_default()));
        }
        "bridge.event" => match req_string(args, "title", "bridge.event") {
            Ok(title) => Command::BridgeEvent {
                title,
                summary: opt_string(args, "summary"),
                urgency: get(args, "urgency").and_then(Value::as_f64),
            },
            Err(message) => return err(message),
        },
        "bridge.speak" => match req_string(args, "text", "bridge.speak") {
            Ok(text) => Command::BridgeSpeak { text },
            Err(message) => return err(message),
        },
        "bridge.webhook" => {
            let url = match req_string(args, "url", "bridge.webhook") {
                Ok(v) => v,
                Err(message) => return err(message),
            };
            let title = match req_string(args, "title", "bridge.webhook") {
                Ok(v) => v,
                Err(message) => return err(message),
            };
            Command::BridgeWebhook {
                url,
                title,
                summary: opt_string(args, "summary"),
            }
        }
        "llm.chat" => match req_string(args, "prompt", "llm.chat") {
            Ok(prompt) => Command::LlmChat {
                provider: opt_string(args, "provider"),
                model: opt_string(args, "model"),
                prompt,
            },
            Err(message) => return err(message),
        },
        "llm.models" => Command::LlmModels {
            provider: opt_string(args, "provider"),
        },
        _ => {
            return err(format!(
                "unknown tool '{name}'. 35 ArtCraft tools (sdr.*) + 5 legacy aliases (sdr_device, sdr_spectrum, sdr_stations, sdr_online, sdr_gnuradio)"
            ));
        }
    };
    ok(dispatch(cmd).await)
}

/// Rename one argument key (legacy names → ArtCraft names), dropping the
/// original. Extra keys pass through untouched.
fn rename_arg(args: &Value, from: &str, to: &str) -> Value {
    rename_args(args, &[(from, to)])
}

fn rename_args(args: &Value, pairs: &[(&str, &str)]) -> Value {
    let mut map = match args.as_object() {
        Some(obj) => obj.clone(),
        None => serde_json::Map::new(),
    };
    for (from, to) in pairs {
        if let Some(value) = map.remove(*from) {
            map.insert((*to).to_string(), value);
        }
    }
    Value::Object(map)
}

// ---------------------------------------------------------------------------
// stdio loop (wire purity per contract §7)
// ---------------------------------------------------------------------------

fn respond(id: &Value, result: Value) {
    let frame = json!({ "jsonrpc": "2.0", "id": id, "result": result });
    if let Ok(line) = serde_json::to_string(&frame) {
        let stdout = std::io::stdout();
        let mut out = stdout.lock();
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    }
}

fn respond_error(id: &Value, code: i64, message: &str) {
    let frame =
        json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } });
    if let Ok(line) = serde_json::to_string(&frame) {
        let stdout = std::io::stdout();
        let mut out = stdout.lock();
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    }
}

/// Newest MCP revision this server speaks.
const PROTOCOL_VERSION: &str = "2026-07-28";
/// Revisions this server can answer in. On `initialize` the client's requested version is
/// echoed when listed, else [`PROTOCOL_VERSION`] (MCP version negotiation, as in devcraft).
/// Claude Code rejected a fixed 2026-07-28 reply ("protocol version is not supported"), BUG-098.
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &[
    PROTOCOL_VERSION,
    "2025-11-25",
    "2025-06-18",
    "2025-03-26",
    "2024-11-05",
];

fn negotiate_protocol(params: Option<&serde_json::Value>) -> &'static str {
    let asked = params
        .and_then(|p| p.get("protocolVersion"))
        .and_then(serde_json::Value::as_str);
    SUPPORTED_PROTOCOL_VERSIONS
        .iter()
        .copied()
        .find(|v| Some(*v) == asked)
        .unwrap_or(PROTOCOL_VERSION)
}

/// Infallible JSON-RPC line loop: empty lines ignored, malformed JSON gets
/// `-32700` without exiting, unknown methods get `-32601`, notifications
/// get no reply, EOF ends the session with `Ok(())`.
pub(crate) async fn run_mcp_stdio() -> Result<(), String> {
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("stdin read: {e}"))?;
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(text) {
            Ok(v) => v,
            Err(_) => {
                respond_error(&Value::Null, -32700, "Parse error");
                continue;
            }
        };
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let is_notification = msg.get("id").is_none();
        let method = msg
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        match method.as_str() {
            "initialize" => respond(
                &id,
                json!({
                    "protocolVersion": negotiate_protocol(msg.get("params")),
                    "capabilities": {
                        "tools": {},
                        "resources": { "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "sdrcraft-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                }),
            ),
            "notifications/initialized" => {}
            "resources/list" => respond(&id, sdrcraft_core::skills::resources_list_json()),
            "resources/read" => {
                let uri = msg
                    .get("params")
                    .and_then(|p| p.get("uri"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                match sdrcraft_core::skills::find_by_uri(uri) {
                    Some(skill) => respond(
                        &id,
                        json!({
                            "contents": [{
                                "uri": skill.uri,
                                "mimeType": "text/markdown",
                                "text": skill.content,
                            }]
                        }),
                    ),
                    None => respond_error(&id, -32002, &format!("Resource not found: {uri}")),
                }
            }
            "tools/list" => respond(&id, json!({ "tools": tools_list() })),
            "tools/call" => {
                let params = msg.get("params").cloned().unwrap_or(json!({}));
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                respond(&id, call_tool(&name, &args).await);
            }
            _ => {
                if !is_notification {
                    respond_error(&id, -32601, "Method not found");
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod bug098_negotiate_tests {
    use super::*;

    #[test]
    fn initialize_echoes_a_supported_client_version() {
        let p = |v: &str| serde_json::json!({ "protocolVersion": v });
        assert_eq!(negotiate_protocol(Some(&p("2024-11-05"))), "2024-11-05");
        assert_eq!(negotiate_protocol(Some(&p("2025-06-18"))), "2025-06-18");
        assert_eq!(negotiate_protocol(Some(&p("1999-01-01"))), PROTOCOL_VERSION);
        assert_eq!(negotiate_protocol(None), PROTOCOL_VERSION);
    }
}
