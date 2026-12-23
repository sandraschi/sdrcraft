#![forbid(unsafe_code)]
//! L2 `sdrcraft-mcp`: `clap` CLI (JSON on every command) + dual-aliased
//! MCP `2026-07-28` stdio server over [`sdrcraft_core::dispatch`].
//!
//! Tool naming (contract §8 + `docs/CONVERSION_DOSSIER.md` §3): every
//! operation is reachable three ways - dotted ArtCraft (`sdr.list_devices`),
//! underscore ArtCraft (`sdr_list_devices`), and the legacy Python
//! portmanteau (`sdr_device` with `operation="list"`). Existing skills and
//! IDE configs keep working with zero edits.
//!
//! Wire contract: zero bytes on `stdout` except single-line JSON-RPC frames;
//! diagnostics on `stderr`; `stdin` EOF exits cleanly.

use clap::{Parser, Subcommand};
use sdrcraft_core::{dispatch, Command};
use serde_json::{json, Value};
mod mcp;
use mcp::{run_mcp_stdio, tools_list};

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

/// CLI surface. Every command emits JSON on stdout.
#[derive(Debug, Parser)]
#[command(
    name = "sdrcraft-mcp",
    version,
    about = "Pure-Rust SDR MCP server + CLI (all output JSON)"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Liveness probe (no hardware, no network).
    Status,
    /// MCP stdio server: line-delimited JSON-RPC 2.0 on stdin/stdout.
    McpStdio,
    /// Device management (list, init, tune, scan, mock).
    Device {
        #[command(subcommand)]
        op: DeviceCmd,
    },
    /// Spectrum analysis + streaming state.
    Spectrum {
        #[command(subcommand)]
        op: SpectrumCmd,
    },
    /// Seeded station database (offline).
    Stations {
        #[command(subcommand)]
        op: StationsCmd,
    },
    /// Online radio databases (network).
    Online {
        #[command(subcommand)]
        op: OnlineCmd,
    },
    /// GNU Radio demod sidecar (network).
    Gnuradio {
        #[command(subcommand)]
        op: GnuradioCmd,
    },
    /// Fleet crossconnects (aiwatcher / speech / webhook).
    Bridge {
        #[command(subcommand)]
        op: BridgeCmd,
    },
    /// LLM chat + model picker (Ollama default `gemma4:12b`).
    Llm {
        #[command(subcommand)]
        op: LlmCmd,
    },
    /// Multi-step workflow runbook for a goal (deterministic guidance).
    Assist {
        /// Objective, e.g. "what is playing on 89.5 MHz right now".
        goal: String,
    },
    /// First-tool hint for a topic (deterministic guidance).
    Hint {
        /// Topic, e.g. "BBC".
        topic: String,
    },
    /// Copy Morse, RTTY, and APRS practice tapes (offline decoder check).
    DecodeCopy,
    /// Round-trip text through Morse, RTTY, or AX.25 APRS encoder/decoder.
    DecodeText {
        #[arg(long, default_value = "morse")]
        mode: String,
        #[arg(long)]
        text: String,
    },
    /// Print the canonical command catalog as JSON or Markdown.
    Commands {
        /// Output JSON object with `commands` array.
        #[arg(long)]
        json: bool,
        /// Output Markdown suitable for `docs/commands.md`.
        #[arg(long)]
        markdown: bool,
    },
}

#[derive(Debug, Subcommand)]
enum DeviceCmd {
    List,
    Init {
        #[arg(long, default_value_t = 0)]
        index: u32,
    },
    Status,
    Health,
    SetFreq {
        #[arg(long)]
        mhz: f64,
    },
    SetGain {
        #[arg(long, default_value = "auto")]
        gain: String,
    },
    TunePreset {
        #[arg(long)]
        name: String,
    },
    Scan {
        #[arg(long)]
        start: f64,
        #[arg(long)]
        end: f64,
        #[arg(long, default_value_t = 1.0)]
        step: f64,
    },
    MockMode {
        /// Omit to query; pass true/false to set.
        #[arg(long)]
        enabled: Option<bool>,
    },
}

#[derive(Debug, Subcommand)]
enum SpectrumCmd {
    Get,
    Waterfall,
    WsStart {
        #[arg(long, default_value = "localhost")]
        host: String,
        #[arg(long, default_value_t = 8765)]
        port: u16,
    },
    WsStop,
    WsStatus,
    AudioStart {
        #[arg(long, default_value = "fm")]
        mode: String,
    },
    AudioStop,
    AudioStatus,
}

#[derive(Debug, Subcommand)]
enum StationsCmd {
    Search {
        #[arg(long, default_value = "")]
        query: String,
        #[arg(long)]
        band: Option<String>,
        #[arg(long)]
        country: Option<String>,
    },
    ByBand {
        #[arg(long)]
        band: String,
    },
    ByCountry {
        #[arg(long)]
        country: String,
    },
    Schedule {
        #[arg(long)]
        callsign: String,
        #[arg(long)]
        day: Option<String>,
    },
    Stats,
}

#[derive(Debug, Subcommand)]
enum OnlineCmd {
    Search {
        #[arg(long, default_value = "")]
        query: String,
        #[arg(long)]
        country: Option<String>,
        #[arg(long)]
        language: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long, default_value_t = 25)]
        limit: u32,
    },
    SignalId {
        #[arg(long)]
        query: String,
    },
}

#[derive(Debug, Subcommand)]
enum GnuradioCmd {
    Health,
    Status,
    Start {
        #[arg(long)]
        mhz: f64,
        #[arg(long, default_value = "fm")]
        mode: String,
        #[arg(long, default_value = "rtl_tcp")]
        source: String,
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        port: Option<u16>,
        #[arg(long, default_value_t = 20.0)]
        gain: f64,
    },
    Stop,
    Devices {
        #[arg(long, default_value = "rtl_tcp")]
        source: String,
    },
}

#[derive(Debug, Subcommand)]
enum BridgeCmd {
    Event {
        #[arg(long)]
        title: String,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long)]
        urgency: Option<f64>,
    },
    Speak {
        #[arg(long)]
        text: String,
    },
    Webhook {
        #[arg(long)]
        url: String,
        #[arg(long)]
        title: String,
        #[arg(long)]
        summary: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum LlmCmd {
    Chat {
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        prompt: String,
    },
    Models {
        #[arg(long)]
        provider: Option<String>,
    },
}

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    sdrcraft_core::error::install_panic_hook();
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Status => emit(dispatch(Command::Status).await),
        Cmd::McpStdio => {
            if let Err(e) = run_mcp_stdio().await {
                eprintln!("sdrcraft-mcp stdio error: {e}");
            }
        }
        Cmd::Device { op } => emit(device_dispatch(op).await),
        Cmd::Spectrum { op } => emit(spectrum_dispatch(op).await),
        Cmd::Stations { op } => emit(stations_dispatch(op).await),
        Cmd::Online { op } => emit(online_dispatch(op).await),
        Cmd::Gnuradio { op } => emit(gnuradio_dispatch(op).await),
        Cmd::Bridge { op } => emit(bridge_dispatch(op).await),
        Cmd::Llm { op } => emit(llm_dispatch(op).await),
        Cmd::Assist { goal } => emit(assist_payload(&goal)),
        Cmd::Hint { topic } => emit(hint_payload(&topic)),
        Cmd::DecodeCopy => emit(dispatch(Command::DecodeCopy).await),
        Cmd::DecodeText { mode, text } => emit(dispatch(Command::DecodeText { mode, text }).await),
        Cmd::Commands { json, markdown } => {
            if markdown && !json {
                print!("{}", commands_markdown());
            } else {
                emit(commands_json());
            }
        }
    }
}

fn commands_json() -> Value {
    let items: Vec<Value> = tools_list()
        .as_array()
        .into_iter()
        .flatten()
        .map(|entry| {
            let id = entry.get("name").and_then(Value::as_str).unwrap_or("");
            let desc = entry
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let mut params: Vec<String> = entry
                .get("inputSchema")
                .and_then(|s| s.get("properties"))
                .and_then(Value::as_object)
                .map(|m| m.keys().cloned().collect())
                .unwrap_or_default();
            params.sort();
            json!({
                "id": id,
                "description": desc,
                "parameters": params,
            })
        })
        .collect();
    json!({ "commands": items })
}

fn commands_markdown() -> String {
    let mut out = String::from(
        "# Commands\n\n\
         Generated from the canonical tool catalog in `crates/sdrcraft-mcp`.\n\
         Do not edit by hand: run `cargo run -p sdrcraft-mcp -- commands --markdown > docs/commands.md`.\n\n",
    );
    if let Some(items) = tools_list().as_array() {
        for entry in items {
            let id = entry.get("name").and_then(Value::as_str).unwrap_or("");
            let desc = entry
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let mut params: Vec<String> = entry
                .get("inputSchema")
                .and_then(|s| s.get("properties"))
                .and_then(Value::as_object)
                .map(|m| m.keys().cloned().collect())
                .unwrap_or_default();
            params.sort();
            out.push_str(&format!("## `{id}`\n\n{desc}\n\n"));
            if params.is_empty() {
                out.push_str("No parameters.\n\n");
            } else {
                let joined = params
                    .iter()
                    .map(|p| format!("`{p}`"))
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push_str(&format!("Parameters: {joined}\n\n"));
            }
        }
    }
    out
}

fn emit(value: Value) {
    println!("{value}");
}

async fn device_dispatch(op: DeviceCmd) -> Value {
    dispatch(match op {
        DeviceCmd::List => Command::DeviceList,
        DeviceCmd::Init { index } => Command::DeviceInit { index },
        DeviceCmd::Status => Command::DeviceStatus,
        DeviceCmd::Health => Command::DeviceHealth,
        DeviceCmd::SetFreq { mhz } => Command::DeviceSetFreq { mhz },
        DeviceCmd::SetGain { gain } => Command::DeviceSetGain { gain },
        DeviceCmd::TunePreset { name } => Command::DeviceTunePreset { name },
        DeviceCmd::Scan { start, end, step } => Command::DeviceScan {
            start_mhz: start,
            end_mhz: end,
            step_mhz: step,
        },
        DeviceCmd::MockMode { enabled } => Command::DeviceMockMode { enabled },
    })
    .await
}

async fn spectrum_dispatch(op: SpectrumCmd) -> Value {
    dispatch(match op {
        SpectrumCmd::Get => Command::SpectrumGet,
        SpectrumCmd::Waterfall => Command::SpectrumWaterfall,
        SpectrumCmd::WsStart { host, port } => Command::SpectrumWsStart { host, port },
        SpectrumCmd::WsStop => Command::SpectrumWsStop,
        SpectrumCmd::WsStatus => Command::SpectrumWsStatus,
        SpectrumCmd::AudioStart { mode } => Command::SpectrumAudioStart { mode },
        SpectrumCmd::AudioStop => Command::SpectrumAudioStop,
        SpectrumCmd::AudioStatus => Command::SpectrumAudioStatus,
    })
    .await
}

async fn stations_dispatch(op: StationsCmd) -> Value {
    dispatch(match op {
        StationsCmd::Search {
            query,
            band,
            country,
        } => Command::StationsSearch {
            query,
            band,
            country,
        },
        StationsCmd::ByBand { band } => Command::StationsByBand { band },
        StationsCmd::ByCountry { country } => Command::StationsByCountry { country },
        StationsCmd::Schedule { callsign, day } => Command::StationsSchedule { callsign, day },
        StationsCmd::Stats => Command::StationsStats,
    })
    .await
}

async fn online_dispatch(op: OnlineCmd) -> Value {
    dispatch(match op {
        OnlineCmd::Search {
            query,
            country,
            language,
            tag,
            limit,
        } => Command::OnlineSearch {
            query,
            country,
            language,
            tag,
            limit,
        },
        OnlineCmd::SignalId { query } => Command::OnlineSignalId { query },
    })
    .await
}

async fn gnuradio_dispatch(op: GnuradioCmd) -> Value {
    dispatch(match op {
        GnuradioCmd::Health => Command::GnuradioHealth,
        GnuradioCmd::Status => Command::GnuradioStatus,
        GnuradioCmd::Start {
            mhz,
            mode,
            source,
            host,
            port,
            gain,
        } => Command::GnuradioStart {
            mhz,
            mode,
            source,
            host,
            port,
            gain,
        },
        GnuradioCmd::Stop => Command::GnuradioStop,
        GnuradioCmd::Devices { source } => Command::GnuradioDevices { source },
    })
    .await
}

async fn bridge_dispatch(op: BridgeCmd) -> Value {
    dispatch(match op {
        BridgeCmd::Event {
            title,
            summary,
            urgency,
        } => Command::BridgeEvent {
            title,
            summary,
            urgency,
        },
        BridgeCmd::Speak { text } => Command::BridgeSpeak { text },
        BridgeCmd::Webhook {
            url,
            title,
            summary,
        } => Command::BridgeWebhook {
            url,
            title,
            summary,
        },
    })
    .await
}

async fn llm_dispatch(op: LlmCmd) -> Value {
    dispatch(match op {
        LlmCmd::Chat {
            provider,
            model,
            prompt,
        } => Command::LlmChat {
            provider,
            model,
            prompt,
        },
        LlmCmd::Models { provider } => Command::LlmModels { provider },
    })
    .await
}

// ---------------------------------------------------------------------------
// Deterministic guidance payloads (sampling helpers without a host sampler)
// ---------------------------------------------------------------------------

pub(crate) fn assist_payload(goal: &str) -> Value {
    json!({
        "success": true,
        "goal": goal,
        "runbook": [
            "1. Probe hardware: sdr.list_devices, then sdr.device_health",
            "2. Unknown band? sdr.stations_search with the station name",
            "3. Known frequency? sdr.set_frequency, then sdr.spectrum",
            "4. History view: sdr.waterfall; program info: sdr.stations_schedule",
            "5. FM audio path: sdr.gnuradio_health, then sdr.gnuradio_start",
        ],
        "note": "Host-side MCP sampling (agentic assist) can execute this runbook step by step; each step is one tool call above.",
    })
}

pub(crate) fn hint_payload(topic: &str) -> Value {
    json!({
        "success": true,
        "topic": topic,
        "first_tool": "sdr.stations_search",
        "arguments": { "query": topic },
        "alternates": ["sdr.online_search", "sdr.set_frequency", "sdr.spectrum"],
    })
}

// ---------------------------------------------------------------------------
// MCP tool catalog
// ---------------------------------------------------------------------------

/// Minimal honest input schema from (name, json-type) pairs + required keys.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::call_tool;

    #[test]
    fn catalog_lists_55_tools() {
        let tools = tools_list();
        let items = tools.as_array().cloned().unwrap_or_default();
        assert_eq!(items.len(), 55);
        let names: Vec<String> = items
            .iter()
            .filter_map(|t| t.get("name").and_then(Value::as_str))
            .map(str::to_string)
            .collect();
        for legacy in [
            "sdr_device",
            "sdr_spectrum",
            "sdr_stations",
            "sdr_online",
            "sdr_gnuradio",
        ] {
            assert!(names.contains(&legacy.to_string()), "missing {legacy}");
        }
        for artcraft in [
            "sdr.list_devices",
            "sdr.spectrum",
            "sdr.stations_search",
            "sdr.online_search",
            "sdr.gnuradio_start",
            "sdr.status",
            "sdr.decode_copy",
            "bridge.event",
            "llm.chat",
        ] {
            assert!(names.contains(&artcraft.to_string()), "missing {artcraft}");
        }
    }

    #[tokio::test]
    async fn unknown_tool_becomes_error_content_not_panic() {
        let out = call_tool("nope.missing", &json!({})).await;
        assert_eq!(out.get("isError").and_then(Value::as_bool), Some(true));
    }

    #[tokio::test]
    async fn legacy_portmanteau_alias_routes_correctly() {
        // Offline-safe aliases (no network): device status, waterfall, stats.
        let status = call_tool("sdr_device", &json!({ "operation": "status" })).await;
        assert!(status.get("isError").is_none());
        let waterfall = call_tool("sdr_spectrum", &json!({ "operation": "waterfall" })).await;
        assert!(waterfall.get("isError").is_none());
        let stats = call_tool("sdr_stations", &json!({ "operation": "stats" })).await;
        assert!(stats.get("isError").is_none());
    }

    #[tokio::test]
    async fn underscore_form_routes_like_dotted() {
        let dotted = call_tool("sdr.stations_stats", &json!({})).await;
        let underscored = call_tool("sdr_stations_stats", &json!({})).await;
        assert!(dotted.get("isError").is_none());
        assert!(underscored.get("isError").is_none());
    }

    #[tokio::test]
    async fn demo_round_trip() {
        // Pure-offline path: seeded DB search + Demo spectrum, no hardware.
        let search = call_tool("sdr.stations_search", &json!({ "query": "BBC" })).await;
        assert!(search.get("isError").is_none());
        let spectrum = call_tool("sdr.spectrum", &json!({})).await;
        assert!(spectrum.get("isError").is_none());
        let tune = call_tool("sdr.tune_preset", &json!({ "name": "BBC LW" })).await;
        assert!(tune.get("isError").is_none());
    }

    #[tokio::test]
    async fn required_params_reject_missing_values() {
        let no_mhz = call_tool("sdr.set_frequency", &json!({})).await;
        assert_eq!(no_mhz.get("isError").and_then(Value::as_bool), Some(true));
        let no_band = call_tool("sdr.stations_by_band", &json!({})).await;
        assert_eq!(no_band.get("isError").and_then(Value::as_bool), Some(true));
        let no_callsign = call_tool("sdr_stations", &json!({ "operation": "schedule" })).await;
        assert_eq!(
            no_callsign.get("isError").and_then(Value::as_bool),
            Some(true)
        );
        let no_gnuradio_mhz = call_tool("sdr_gnuradio", &json!({ "operation": "start" })).await;
        assert_eq!(
            no_gnuradio_mhz.get("isError").and_then(Value::as_bool),
            Some(true)
        );
        let no_scan_end = call_tool("sdr.scan", &json!({ "start_mhz": 88.0 })).await;
        assert_eq!(
            no_scan_end.get("isError").and_then(Value::as_bool),
            Some(true)
        );
    }

    #[tokio::test]
    async fn unknown_legacy_operation_lists_valid_operations() {
        let out = call_tool("sdr_device", &json!({ "operation": "defrag" })).await;
        assert_eq!(out.get("isError").and_then(Value::as_bool), Some(true));
        let text = out
            .get("content")
            .and_then(Value::as_array)
            .and_then(|c| c.first().cloned())
            .and_then(|m| m.get("text").cloned())
            .and_then(|t| t.as_str().map(str::to_string))
            .unwrap_or_default();
        assert!(text.contains("valid_operations"));
    }
}
