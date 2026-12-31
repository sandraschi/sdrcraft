//! L3 `sdrcraft-app`: immediate-mode `egui` dashboard calling `sdrcraft-core` in-process.
//!
//! Chrome contract (fleet shell, adapted from the `rust-devices-mcp`
//! blueprint): `harsh_visuals` dark + `crisp_light_visuals` light, vector
//! Sun/Moon toggle, `Ctrl+Wheel` zoom + reset pill, `Chat` (`gemma4:12b`),
//! `Settings` (OS vault off the UI thread + JSON registry), `Help`,
//! `Raw JSON`. Domain pages mirror the 11 legacy webapp routes in nav order
//! (see `docs/UI_PARITY.md`); the blueprint `Crossconnect` page is merged
//! into `App Hub` (adopted targets + bridge quick-send).
//!
//! Thread law (contract sect. 5): zero sync I/O on `ui()` - every action goes
//! through [`SdrApp::spawn`] over the `mpsc` job channel; `vault` (OS
//! Credential Manager) is touched only inside background tasks.

use eframe::egui;
use sdrcraft_core::{dispatch, Command};
use serde_json::Value;
use std::collections::VecDeque;
use std::future::Future;
use std::sync::mpsc;

use crate::{registry, vault};

mod help_center;
mod jobs;
mod menu;
mod pages_aux;
mod pages_library;
mod pages_listen;
mod pages_rf;
mod panadapter;
mod theme;

use pages_rf::ensure_rsp_helper;
use theme::*;

/// Domain pages in legacy nav order, then the fleet `Raw JSON` page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Spectrum,
    Waterfall,
    Stations,
    Tools,
    Status,
    AppHub,
    Chat,
    Help,
    Settings,
    Logs,
    Raw,
}

impl Page {
    fn label(&self) -> &'static str {
        match self {
            Self::Overview => "Listen",
            Self::Spectrum => "Spectrum",
            Self::Waterfall => "Waterfall",
            Self::Stations => "Stations",
            Self::Tools => "Tools",
            Self::Status => "Status",
            Self::AppHub => "App Hub",
            Self::Chat => "AI Command",
            Self::Help => "Help",
            Self::Settings => "Settings",
            Self::Logs => "Logs",
            Self::Raw => "Raw JSON",
        }
    }

    fn all() -> &'static [Page] {
        use Page::*;
        &[
            Overview, Spectrum, Waterfall, Stations, Tools, Status, AppHub, Chat, Help, Settings,
            Logs, Raw,
        ]
    }
}

/// Which help window is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Overlay {
    None,
    Palette,
    Shortcuts,
    HelpCenter,
    Licenses,
    About,
}

/// Boot latch: initial/auto-load tasks fire exactly once (no per-frame
/// task storms - contract sect. 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoadState {
    Unloaded,
    Loading,
    Loaded,
}

enum Job {
    Status(Value),
    Decode(Value),
    Devices(Value),
    Spectrum { freqs: Vec<f64>, power: Vec<f64> },
    SpectrumError(String),
    Stations(Value),
    Online(Value),
    Gnuradio(Value),
    Chat(String),
    ChatModels(Value),
    Bridge(Value),
    Scan(Value),
    Recordings(Value),
    Bookmarks(Vec<sdrcraft_core::bookmarks::Bookmark>),
    Audio(Value),
    VaultStatus { line: String, key_present: bool },
}

// ---------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------

pub struct SdrApp {
    page: Page,
    dark_mode: bool,
    applied_dark: bool,
    skin: AppSkin,
    applied_skin: AppSkin,
    zoom_saved: f32,
    /// The saved zoom waits for the first `ui` call, when the window has a size.
    zoom_pending: bool,
    boot: LoadState,
    rt: tokio::runtime::Runtime,
    tx: mpsc::Sender<Job>,
    rx: mpsc::Receiver<Job>,
    pending: u32,
    status_line: String,
    log: VecDeque<String>,
    raw: String,
    // Domain snapshots (latest payloads per area).
    status_json: Value,
    devices_json: Value,
    health_json: Value,
    spectrum_freqs: Vec<f64>,
    spectrum_power: Vec<f64>,
    peak_hold: Vec<f64>,
    show_peak_hold: bool,
    show_band_plan: bool,
    colormap: panadapter::WaterfallColormap,
    wf_min_db: f32,
    wf_max_db: f32,
    wf_texture: Option<egui::TextureHandle>,
    wf_dirty: bool,
    tune_step_khz: f64,
    passband_khz: f64,
    vfo_offset_hz: f64,
    span_zoom: f64,
    onboarding_dismissed: bool,
    dsp_mode: String,
    squelch_db: f32,
    agc_mode: String,
    rsp_rf_notch: bool,
    rsp_dab_notch: bool,
    rsp_bias_t: bool,
    rsp_bw_khz: u32,
    waterfall_rows: VecDeque<Vec<f32>>,
    stations_json: Value,
    stations_query: String,
    stations_band: String,
    stations_detail: String,
    sched_callsign: String,
    sched_day: String,
    sched_json: Value,
    online_query: String,
    online_json: Value,
    signal_query: String,
    signal_json: Value,
    tune_mhz: f64,
    gain_auto: bool,
    gain_db: f32,
    preset_name: String,
    scan_start: f64,
    scan_end: f64,
    scan_step: f64,
    scan_json: Value,
    recordings_json: Value,
    bookmarks: Vec<sdrcraft_core::bookmarks::Bookmark>,
    bookmark_name_input: String,
    audio_volume: f32,
    audio_muted: bool,
    gnuradio_mode: String,
    gnuradio_mhz: f64,
    gnuradio_json: Value,
    // Chat.
    chat_log: Vec<(String, String)>,
    chat_input: String,
    // Fleet LLM card.
    llm_provider: String,
    llm_base: String,
    llm_model: String,
    llm_models: Vec<String>,
    llm_status: String,
    llm_key_present: bool,
    llm_key_input: String,
    // Targets registry.
    registry: registry::Registry,
    adopt_host: String,
    adopt_port: String,
    adopt_kind: String,
    adopt_label: String,
    // Bridge quick-send (App Hub).
    bridge_title: String,
    bridge_summary: String,
    bridge_url: String,
    speak_text: String,
    // Logs page.
    logs_filter: String,
    // Help page & Craft overlays.
    help_tab: usize,
    help_center_tab: help_center::HelpCenterTab,
    help_doc_idx: usize,
    palette_filter: String,
    shortcuts_filter: String,
    show_sidebar: bool,
    lang_de: bool,
    overlay: Overlay,
    decode_report: String,
    decode_mode: String,
    decode_input: String,
    audio_running: bool,
    live_sweep: bool,
    last_sweep: std::time::Instant,
    front_rsp: bool,
}

impl SdrApp {
    pub fn new(ctx: &egui::Context) -> Self {
        let (dark_mode, skin, zoom_saved, page_idx, llm_provider, llm_base, llm_model) =
            load_ui_state();
        apply_skin(ctx, skin);
        let rt = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("sdrcraft-app-worker")
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                eprintln!("sdrcraft-app: cannot build async runtime: {e}");
                std::process::exit(1);
            }
        };
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            page: Page::all().get(page_idx).copied().unwrap_or(Page::Overview),
            dark_mode,
            applied_dark: dark_mode,
            skin,
            applied_skin: skin,
            zoom_saved,
            zoom_pending: true,
            boot: LoadState::Unloaded,
            rt,
            tx,
            rx,
            pending: 0,
            status_line: "ready".to_string(),
            log: VecDeque::new(),
            raw: String::new(),
            status_json: Value::Null,
            devices_json: Value::Null,
            health_json: Value::Null,
            spectrum_freqs: Vec::new(),
            spectrum_power: Vec::new(),
            peak_hold: Vec::new(),
            show_peak_hold: true,
            show_band_plan: true,
            colormap: panadapter::WaterfallColormap::Turbo,
            wf_min_db: -100.0,
            wf_max_db: 0.0,
            wf_texture: None,
            wf_dirty: true,
            tune_step_khz: 25.0,
            passband_khz: 150.0,
            vfo_offset_hz: 0.0,
            span_zoom: 1.0,
            onboarding_dismissed: false,
            dsp_mode: "wfm".to_string(),
            squelch_db: -120.0,
            agc_mode: "medium".to_string(),
            rsp_rf_notch: false,
            rsp_dab_notch: false,
            rsp_bias_t: false,
            rsp_bw_khz: 1536,
            waterfall_rows: VecDeque::new(),
            stations_json: Value::Null,
            stations_query: "BBC".to_string(),
            stations_band: "All".to_string(),
            stations_detail: String::new(),
            sched_callsign: "BBC LW".to_string(),
            sched_day: String::new(),
            sched_json: Value::Null,
            online_query: "jazz".to_string(),
            online_json: Value::Null,
            signal_query: "FT8".to_string(),
            signal_json: Value::Null,
            tune_mhz: 101.5,
            gain_auto: true,
            gain_db: 20.0,
            preset_name: "BBC LW".to_string(),
            scan_start: 88.0,
            scan_end: 89.0,
            scan_step: 1.0,
            scan_json: Value::Null,
            recordings_json: Value::Null,
            bookmarks: sdrcraft_core::bookmarks::load_bookmarks(
                &sdrcraft_core::bookmarks::default_bookmarks_path(),
            ),
            bookmark_name_input: String::new(),
            audio_volume: 1.0,
            audio_muted: false,
            gnuradio_mode: "fm".to_string(),
            gnuradio_mhz: 101.5,
            gnuradio_json: Value::Null,
            chat_log: Vec::new(),
            chat_input: String::new(),
            llm_provider,
            llm_base,
            llm_model,
            llm_models: Vec::new(),
            llm_status: "not tested".to_string(),
            llm_key_present: false,
            llm_key_input: String::new(),
            registry: registry::load(),
            adopt_host: "127.0.0.1".to_string(),
            adopt_port: "1234".to_string(),
            adopt_kind: "rtl_tcp".to_string(),
            adopt_label: String::new(),
            bridge_title: String::new(),
            bridge_summary: String::new(),
            bridge_url: String::new(),
            speak_text: String::new(),
            logs_filter: String::new(),
            help_tab: 0,
            help_center_tab: help_center::HelpCenterTab::GetStarted,
            help_doc_idx: 0,
            palette_filter: String::new(),
            shortcuts_filter: String::new(),
            show_sidebar: true,
            lang_de: false,
            overlay: Overlay::None,
            decode_report: String::new(),
            decode_mode: "morse".to_string(),
            decode_input: "CQ DE SDR".to_string(),
            audio_running: false,
            live_sweep: false,
            last_sweep: std::time::Instant::now(),
            front_rsp: false,
        };
        app.push_log("boot: UI state loaded");
        app.spawn_vault_probe();
        app.spawn_devices();
        app.spawn_health();
        app.spawn_spectrum();
        app
    }

    /// Boot full state without opening a window (used by `--smoke`).
    pub fn boot_headless() -> Self {
        let status_json = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map(|rt| rt.block_on(dispatch(Command::Status)))
            .unwrap_or_else(|_| serde_json::json!({"success": false}));
        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                eprintln!("smoke: cannot build runtime: {e}");
                std::process::exit(1);
            }
        };
        let (tx, rx) = mpsc::channel();
        Self::minimal(status_json, runtime, tx, rx)
    }

    pub(super) fn tr(&self, key: &'static str) -> &'static str {
        let code = if self.lang_de { "de" } else { "en" };
        crate::i18n::id(code, key)
    }

    /// Raw-payload length for `--smoke` diagnostics.
    pub fn status_len(&self) -> usize {
        self.raw.chars().count()
    }

    fn minimal(
        status_json: Value,
        rt: tokio::runtime::Runtime,
        tx: mpsc::Sender<Job>,
        rx: mpsc::Receiver<Job>,
    ) -> Self {
        // Built from caller-provided runtime + channel (no fallible builds
        // in here - the only failure exit lives in `boot_headless`).
        Self {
            page: Page::Overview,
            dark_mode: true,
            applied_dark: true,
            skin: AppSkin::ObsidianCyan,
            applied_skin: AppSkin::ObsidianCyan,
            zoom_saved: 1.0,
            zoom_pending: false,
            boot: LoadState::Loaded,
            rt,
            tx,
            rx,
            pending: 0,
            status_line: "headless smoke".to_string(),
            log: VecDeque::new(),
            raw: serde_json::to_string_pretty(&status_json).unwrap_or_default(),
            status_json,
            devices_json: Value::Null,
            health_json: Value::Null,
            spectrum_freqs: Vec::new(),
            spectrum_power: Vec::new(),
            peak_hold: Vec::new(),
            show_peak_hold: true,
            show_band_plan: true,
            colormap: panadapter::WaterfallColormap::Turbo,
            wf_min_db: -100.0,
            wf_max_db: 0.0,
            wf_texture: None,
            wf_dirty: true,
            tune_step_khz: 25.0,
            passband_khz: 150.0,
            vfo_offset_hz: 0.0,
            span_zoom: 1.0,
            onboarding_dismissed: false,
            dsp_mode: "wfm".to_string(),
            squelch_db: -120.0,
            agc_mode: "medium".to_string(),
            rsp_rf_notch: false,
            rsp_dab_notch: false,
            rsp_bias_t: false,
            rsp_bw_khz: 1536,
            waterfall_rows: VecDeque::new(),
            stations_json: Value::Null,
            stations_query: String::new(),
            stations_band: "All".to_string(),
            stations_detail: String::new(),
            sched_callsign: String::new(),
            sched_day: String::new(),
            sched_json: Value::Null,
            online_query: String::new(),
            online_json: Value::Null,
            signal_query: String::new(),
            signal_json: Value::Null,
            tune_mhz: 101.5,
            gain_auto: true,
            gain_db: 20.0,
            preset_name: String::new(),
            scan_start: 88.0,
            scan_end: 89.0,
            scan_step: 1.0,
            scan_json: Value::Null,
            recordings_json: Value::Null,
            bookmarks: sdrcraft_core::bookmarks::load_bookmarks(
                &sdrcraft_core::bookmarks::default_bookmarks_path(),
            ),
            bookmark_name_input: String::new(),
            audio_volume: 1.0,
            audio_muted: false,
            gnuradio_mode: "fm".to_string(),
            gnuradio_mhz: 101.5,
            gnuradio_json: Value::Null,
            chat_log: Vec::new(),
            chat_input: String::new(),
            llm_provider: "ollama".to_string(),
            llm_base: String::new(),
            llm_model: "gemma4:12b".to_string(),
            llm_models: Vec::new(),
            llm_status: "not tested".to_string(),
            llm_key_present: false,
            llm_key_input: String::new(),
            registry: registry::Registry::default(),
            adopt_host: String::new(),
            adopt_port: String::new(),
            adopt_kind: "rtl_tcp".to_string(),
            adopt_label: String::new(),
            bridge_title: String::new(),
            bridge_summary: String::new(),
            bridge_url: String::new(),
            speak_text: String::new(),
            logs_filter: String::new(),
            help_tab: 0,
            help_center_tab: help_center::HelpCenterTab::GetStarted,
            help_doc_idx: 0,
            palette_filter: String::new(),
            shortcuts_filter: String::new(),
            show_sidebar: true,
            lang_de: false,
            overlay: Overlay::None,
            decode_report: String::new(),
            decode_mode: "morse".to_string(),
            decode_input: "CQ DE SDR".to_string(),
            audio_running: false,
            live_sweep: false,
            last_sweep: std::time::Instant::now(),
            front_rsp: false,
        }
    }

    // ----- job plumbing -----
}

fn ui_state_path() -> Option<std::path::PathBuf> {
    std::env::var("LOCALAPPDATA").ok().map(|base| {
        std::path::PathBuf::from(base)
            .join("sdrcraft-mcp")
            .join("ui.json")
    })
}

fn load_ui_state() -> (bool, AppSkin, f32, usize, String, String, String) {
    let mut dark = true;
    let mut skin_opt: Option<AppSkin> = None;
    let mut zoom = 1.0f32;
    let mut page = 0usize;
    let mut provider = "ollama".to_string();
    let mut base = String::new();
    let mut model = "gemma4:12b".to_string();
    if let Some(path) = ui_state_path() {
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(doc) = serde_json::from_str::<Value>(&text) {
                if let Some(v) = doc.get("dark_mode").and_then(Value::as_bool) {
                    dark = v;
                }
                if let Some(v) = doc.get("skin").and_then(Value::as_str) {
                    skin_opt = AppSkin::from_id(v);
                }
                if let Some(v) = doc.get("zoom").and_then(Value::as_f64) {
                    let v = v as f32;
                    if v.is_finite() && (0.6..=2.5).contains(&v) {
                        zoom = v;
                    }
                }
                if let Some(v) = doc.get("page").and_then(Value::as_u64) {
                    page = v as usize;
                }
                if let Some(v) = doc.get("llm_provider").and_then(Value::as_str) {
                    provider = v.to_string();
                }
                if let Some(v) = doc.get("llm_base").and_then(Value::as_str) {
                    base = v.to_string();
                }
                if let Some(v) = doc.get("llm_model").and_then(Value::as_str) {
                    model = v.to_string();
                }
            }
        }
    }
    let skin = skin_opt.unwrap_or(if dark {
        AppSkin::ObsidianCyan
    } else {
        AppSkin::CrispLight
    });
    (skin.is_dark(), skin, zoom, page, provider, base, model)
}

// ---------------------------------------------------------------------------
// Frame
// ---------------------------------------------------------------------------

impl eframe::App for SdrApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Boot latch: exactly one boot task set (no per-frame storms).
        if self.boot == LoadState::Unloaded {
            self.boot = LoadState::Loading;
            self.spawn_boot();
            self.boot = LoadState::Loaded;
        }
        // Set before the window has a size, the zoom would scale egui's 10000 point
        // placeholder window, and the first frame would be huge (BUG-149).
        let zoom_applied = std::mem::take(&mut self.zoom_pending);
        if zoom_applied {
            ui.ctx().set_zoom_factor(self.zoom_saved);
        } else {
            handle_zoom(ui.ctx());
        }
        self.drain(ui.ctx());

        egui::Panel::top("sdrcraft_menu").show(ui, |ui| {
            self.menu_bar(ui);
        });

        egui::Panel::top("sdr_topbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("SDRCraft");
                ui.small(if self.lang_de { "Empfang" } else { "Receive" });
                ui.separator();
                theme_toggle_button(ui, &mut self.dark_mode);
                if self.dark_mode != self.applied_dark {
                    self.skin = if self.dark_mode {
                        AppSkin::ObsidianCyan
                    } else {
                        AppSkin::CrispLight
                    };
                    apply_skin(ui.ctx(), self.skin);
                    self.applied_dark = self.dark_mode;
                    self.applied_skin = self.skin;
                    self.save_fields();
                } else if self.skin != self.applied_skin {
                    self.dark_mode = self.skin.is_dark();
                    self.applied_dark = self.dark_mode;
                    apply_skin(ui.ctx(), self.skin);
                    self.applied_skin = self.skin;
                    self.save_fields();
                }
                // Zoom pill doubles as the reset button.
                let zoom_label = format!("{}%", (ui.ctx().zoom_factor() * 100.0).round());
                if ui
                    .button(zoom_label)
                    .on_hover_text("UI zoom (Ctrl+wheel); click resets to 100%")
                    .clicked()
                {
                    ui.ctx().set_zoom_factor(1.0);
                    self.zoom_saved = 1.0;
                    self.save_fields();
                }
                // In the frame that sets the zoom, `zoom_factor` still returns the old value.
                let zoom_now = ui.ctx().zoom_factor();
                if !zoom_applied && (zoom_now - self.zoom_saved).abs() > f32::EPSILON {
                    self.zoom_saved = zoom_now;
                    self.save_fields();
                }
                ui.separator();
                let mock = self
                    .devices_json
                    .get("mock_mode")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                status_pill(
                    ui,
                    if mock {
                        "Demo Mode (No Dongle)"
                    } else {
                        "Hardware (rtl_tcp)"
                    },
                    !mock,
                    mock,
                );
                if ui
                    .button(if mock {
                        "Try Hardware"
                    } else {
                        "Use Demo Mode"
                    })
                    .on_hover_text("Switch between synthetic Demo IQ and live rtl_tcp hardware")
                    .clicked()
                {
                    self.spawn_mock(Some(!mock));
                    self.spawn_devices();
                    self.spawn_spectrum();
                }
                let audio_label = if self.audio_running {
                    "Stop Audio"
                } else {
                    "Play Demo FM"
                };
                if ui
                    .button(audio_label)
                    .on_hover_text("Play or stop demodulated FM audio via cpal")
                    .clicked()
                {
                    self.spawn_audio_toggle();
                }
                ui.separator();
                if self.pending > 0 {
                    ui.small(format!("{} jobs", self.pending));
                } else {
                    ui.small(&self.status_line);
                }
            });
        });

        if self.show_sidebar {
            egui::Panel::left("sdr_nav")
                .resizable(false)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.small(if self.lang_de { "Seiten" } else { "Pages" });
                        ui.separator();
                        for page in Page::all() {
                            self.nav_button(ui, *page);
                        }
                    });
                });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .show(ui, |ui| match self.page {
                    Page::Overview => self.page_overview(ui),
                    Page::Spectrum => self.page_spectrum(ui),
                    Page::Waterfall => self.page_waterfall(ui),
                    Page::Stations => self.page_stations(ui),
                    Page::Tools => self.page_tools(ui),
                    Page::Status => self.page_status(ui),
                    Page::AppHub => self.page_apphub(ui),
                    Page::Chat => self.page_chat(ui),
                    Page::Help => self.page_help(ui),
                    Page::Settings => self.page_settings(ui),
                    Page::Logs => self.page_logs(ui),
                    Page::Raw => self.page_raw(ui),
                });
        });

        if self.live_sweep
            && self.pending == 0
            && self.last_sweep.elapsed() >= std::time::Duration::from_millis(250)
        {
            self.last_sweep = std::time::Instant::now();
            self.spawn_spectrum();
        }
        if self.live_sweep {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        }
        if self.pending > 0 {
            ui.ctx().request_repaint();
        }
        self.handle_global_hotkeys(ui.ctx());
        self.draw_overlay(ui.ctx());
    }
}

// ---------------------------------------------------------------------------
// Domain pages (legacy nav order + Raw JSON)
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Parity & visual regression tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod parity_tests {
    use super::*;
    use egui_kittest::Harness;

    #[test]
    fn glyph_source_scan() {
        const ALLOWED: &[char] = &['\u{00b0}', '\u{00d7}', '\u{00b7}', '\u{2026}'];
        let sources: &[(&str, &str)] = &[
            ("mod.rs", include_str!("mod.rs")),
            ("help_center.rs", include_str!("help_center.rs")),
            ("theme.rs", include_str!("theme.rs")),
            ("jobs.rs", include_str!("jobs.rs")),
            ("menu.rs", include_str!("menu.rs")),
            ("pages_rf.rs", include_str!("pages_rf.rs")),
            ("pages_listen.rs", include_str!("pages_listen.rs")),
            ("panadapter.rs", include_str!("panadapter.rs")),
            ("pages_library.rs", include_str!("pages_library.rs")),
            ("pages_aux.rs", include_str!("pages_aux.rs")),
        ];
        let mut offenders = Vec::new();
        for (name, source) in sources {
            for (idx, ch) in source.char_indices() {
                if !ch.is_ascii() && !ALLOWED.contains(&ch) {
                    offenders.push((*name, idx, ch));
                    if offenders.len() >= 8 {
                        break;
                    }
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "non-allowlisted glyphs in app modules: {offenders:?}"
        );
    }

    #[test]
    fn hero_kpi_card() {
        let mut harness = Harness::new_ui(|ui| {
            hero_kpi(ui, "RTL-SDR", "Mock", SKY);
        });
        harness.snapshot("hero_kpi");
    }

    #[test]
    fn status_pills() {
        let mut harness = Harness::new_ui(|ui| {
            status_pill(ui, "Online", true, false);
            status_pill(ui, "Demo data", false, true);
            status_pill(ui, "Offline", false, false);
        });
        harness.snapshot("pills");
    }

    #[test]
    fn spectrum_canvas_demo() {
        let mut gen = sdrcraft_core::sdr::MockIq::new(2_048_000.0, 227_000_000.0, 42);
        let samples = gen.generate(4096);
        let (freqs, power) = sdrcraft_core::sdr::compute_spectrum(&samples, 2_048_000.0);
        let mut harness = Harness::new_ui(|ui| {
            pages_rf::spectrum_canvas(ui, &freqs, &power);
        });
        harness.snapshot("spectrum_demo");
    }
}
