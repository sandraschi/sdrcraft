//! Async background job spawners, channel drain, and UI state persistence.

use super::*;

impl SdrApp {
    pub(super) fn spawn<F>(&mut self, make: impl FnOnce() -> F + Send + 'static)
    where
        F: Future<Output = Job> + Send + 'static,
    {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let _ = tx.send(make().await);
        });
        self.pending += 1;
        self.save_fields();
    }

    pub(super) fn push_log(&mut self, line: &str) {
        self.log.push_back(line.to_string());
        while self.log.len() > 200 {
            self.log.pop_front();
        }
    }

    pub(super) fn note(&mut self, line: impl Into<String>) {
        let line = line.into();
        self.status_line = line.clone();
        self.push_log(&line);
    }

    pub(super) fn show_raw(&mut self, value: &Value) {
        self.raw = serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string());
    }

    pub(super) fn drain(&mut self, ctx: &egui::Context) {
        while let Ok(job) = self.rx.try_recv() {
            self.pending = self.pending.saturating_sub(1);
            match job {
                Job::Decode(value) => {
                    if let Some(decoded) = value.get("decoded").and_then(Value::as_str) {
                        let mode = value.get("mode").and_then(Value::as_str).unwrap_or("");
                        self.decode_report = format!(
                            "{} decoded: {decoded} (practice modem, live=false)",
                            mode.to_uppercase()
                        );
                    } else {
                        let morse = value.get("morse").and_then(Value::as_str).unwrap_or("");
                        let rtty = value.get("rtty").and_then(Value::as_str).unwrap_or("");
                        let aprs = value.get("aprs").and_then(Value::as_str).unwrap_or("");
                        let reason = value.get("reason").and_then(Value::as_str).unwrap_or("");
                        self.decode_report =
                            format!("Morse: {morse}\nRTTY: {rtty}\nAPRS: {aprs}\n{reason}");
                    }
                    self.show_raw(&value);
                    self.note("decoder tapes copied");
                }
                Job::Status(value) => {
                    self.status_json = value.clone();
                    self.show_raw(&value);
                    if let Some(front) = value.get("front").and_then(Value::as_str) {
                        self.front_rsp = front == "rsp1b";
                    }
                    if value.get("success").and_then(Value::as_bool) == Some(false) {
                        self.note(
                            value
                                .get("error")
                                .and_then(Value::as_str)
                                .unwrap_or("request failed"),
                        );
                    } else if let Some(msg) = value.get("message").and_then(Value::as_str) {
                        if msg.contains("RSP1B") || msg.contains("Frequency set") {
                            self.note(msg);
                        } else {
                            self.note("connected to sdrcraft-core (in-process)");
                        }
                    } else {
                        self.note("connected to sdrcraft-core (in-process)");
                    }
                }
                Job::Devices(value) => {
                    self.devices_json = value.clone();
                    self.show_raw(&value);
                    self.note("device list refreshed");
                }
                Job::Spectrum { freqs, power } => {
                    // Store 256-bin raw dBFS row for live colormap + dynamic range re-rendering.
                    let row: Vec<f32> = if power.is_empty() {
                        Vec::new()
                    } else {
                        let step = (power.len() / 256).max(1);
                        (0..power.len())
                            .step_by(step)
                            .map(|i| panadapter::bin_peak(&power, i, step) as f32)
                            .collect()
                    };
                    if !row.is_empty() {
                        self.waterfall_rows.push_back(row);
                        while self.waterfall_rows.len() > panadapter::WATERFALL_MAX_ROWS {
                            self.waterfall_rows.pop_front();
                        }
                        self.wf_dirty = true;
                    }
                    panadapter::update_peak_hold(&mut self.peak_hold, &power);
                    self.spectrum_freqs = freqs;
                    self.spectrum_power = power;
                    self.note("spectrum refreshed");
                }
                Job::SpectrumError(err) => {
                    self.note(format!("spectrum: {err}"));
                }
                Job::Stations(value) => {
                    self.stations_json = value.clone();
                    self.show_raw(&value);
                    self.note("station query complete");
                }
                Job::Online(value) => {
                    self.online_json = value.clone();
                    self.show_raw(&value);
                    self.note("online lookup complete");
                }
                Job::Gnuradio(value) => {
                    self.gnuradio_json = value.clone();
                    self.show_raw(&value);
                    self.note("sidecar op complete");
                }
                Job::Chat(reply) => {
                    self.chat_log.push(("assistant".to_string(), reply));
                    self.note("chat reply received");
                }
                Job::ChatModels(value) => {
                    let mut models = Vec::new();
                    if let Some(items) = value.get("models").and_then(Value::as_array) {
                        for m in items {
                            if let Some(name) = m.as_str() {
                                models.push(name.to_string());
                            }
                        }
                    }
                    self.llm_models = models;
                    self.llm_status = "connected".to_string();
                    self.show_raw(&value);
                    self.note("model list elicited");
                }
                Job::Bridge(value) => {
                    self.show_raw(&value);
                    self.note("bridge call complete");
                }
                Job::Scan(value) => {
                    self.scan_json = value.clone();
                    self.show_raw(&value);
                    self.note("scan complete");
                }
                Job::Recordings(value) => {
                    self.recordings_json = value.clone();
                    self.show_raw(&value);
                    self.note("recordings refreshed");
                }
                Job::Bookmarks(list) => {
                    self.bookmarks = list;
                    self.note(format!("{} bookmark(s)", self.bookmarks.len()));
                }
                Job::Audio(value) => {
                    self.audio_running = value
                        .get("running")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    self.show_raw(&value);
                    self.note(if self.audio_running {
                        "demo FM audio playing"
                    } else {
                        "audio stopped"
                    });
                }
                Job::VaultStatus { line, key_present } => {
                    self.llm_status = line.clone();
                    self.llm_key_present = key_present;
                    self.note(line);
                }
            }
        }
        if self.pending > 0 {
            ctx.request_repaint();
        }
    }

    // ----- spawn helpers (one per domain action) -----

    pub(super) fn spawn_status(&mut self) {
        self.spawn(|| async { Job::Status(dispatch(Command::Status).await) });
    }

    pub(super) fn spawn_decode(&mut self) {
        self.spawn(|| async { Job::Decode(dispatch(Command::DecodeCopy).await) });
    }

    pub(super) fn spawn_decode_text(&mut self, mode: String, text: String) {
        self.spawn(move || async move {
            Job::Decode(dispatch(Command::DecodeText { mode, text }).await)
        });
    }

    pub(super) fn spawn_devices(&mut self) {
        self.spawn(|| async { Job::Devices(dispatch(Command::DeviceList).await) });
    }

    pub(super) fn spawn_health(&mut self) {
        self.spawn(|| async { Job::Status(dispatch(Command::DeviceHealth).await) });
    }

    pub(super) fn spawn_boot(&mut self) {
        self.spawn_status();
        self.spawn_devices();
        self.spawn_health();
    }

    pub(super) fn spawn_spectrum(&mut self) {
        self.spawn(|| async {
            let value = dispatch(Command::SpectrumGet).await;
            if let Some(err) = value.get("error").and_then(Value::as_str) {
                return Job::SpectrumError(err.to_string());
            }
            let freqs = value
                .get("frequencies")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_default();
            let power = value
                .get("spectrum")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_default();
            Job::Spectrum { freqs, power }
        });
    }

    pub(super) fn spawn_front(&mut self, name: &'static str) {
        self.spawn(move || async move {
            if name == "rsp1b" {
                if let Err(err) = ensure_rsp_helper().await {
                    return Job::Status(serde_json::json!({
                        "success": false,
                        "kind": "offline",
                        "error": err,
                    }));
                }
            }
            Job::Status(
                dispatch(Command::DeviceSetFront {
                    name: name.to_string(),
                })
                .await,
            )
        });
    }

    pub(super) fn spawn_tune(&mut self, mhz: f64) {
        self.spawn(
            move || async move { Job::Status(dispatch(Command::DeviceSetFreq { mhz }).await) },
        );
    }

    pub(super) fn spawn_gain(&mut self, gain: String) {
        self.spawn(
            move || async move { Job::Status(dispatch(Command::DeviceSetGain { gain }).await) },
        );
    }

    pub(super) fn spawn_preset(&mut self, name: String) {
        self.spawn(move || async move {
            Job::Status(dispatch(Command::DeviceTunePreset { name }).await)
        });
    }

    pub(super) fn spawn_scan(&mut self, start_mhz: f64, end_mhz: f64, step_mhz: f64) {
        self.spawn(move || async move {
            Job::Scan(
                dispatch(Command::DeviceScan {
                    start_mhz,
                    end_mhz,
                    step_mhz,
                })
                .await,
            )
        });
    }

    pub(super) fn spawn_mock(&mut self, enabled: Option<bool>) {
        // Jobs run in parallel, so switching inside one let the device list and
        // the spectrum read the old mode. A forced mode needs no probe.
        if enabled.is_some() {
            self.rt
                .block_on(dispatch(Command::DeviceMockMode { enabled }));
        }
        self.spawn(move || async move {
            Job::Status(dispatch(Command::DeviceMockMode { enabled }).await)
        });
    }

    pub(super) fn spawn_audio_toggle(&mut self) {
        let start = !self.audio_running;
        let mode = self.dsp_mode.clone();
        self.spawn(move || async move {
            if start {
                Job::Audio(dispatch(Command::SpectrumAudioStart { mode }).await)
            } else {
                Job::Audio(dispatch(Command::SpectrumAudioStop).await)
            }
        });
    }

    pub(super) fn spawn_dsp_config(&mut self) {
        let mode = Some(self.dsp_mode.clone());
        let squelch_db = Some(self.squelch_db);
        let agc = Some(self.agc_mode.clone());
        self.spawn(move || async move {
            Job::Status(
                dispatch(Command::DspConfig {
                    mode,
                    squelch_db,
                    agc,
                })
                .await,
            )
        });
    }

    pub(super) fn spawn_record_snapshot(&mut self, kind: &'static str) {
        let k = kind.to_string();
        self.spawn(move || async move {
            let _ = dispatch(Command::RecordSnapshot { kind: k }).await;
            Job::Recordings(dispatch(Command::ListRecordings).await)
        });
    }

    pub(super) fn spawn_list_recordings(&mut self) {
        self.spawn(move || async move { Job::Recordings(dispatch(Command::ListRecordings).await) });
    }

    pub(super) fn spawn_load_sigmf(&mut self, path: String) {
        self.spawn(move || async move {
            let v = dispatch(Command::LoadSigmf { path }).await;
            let freqs = v
                .get("frequencies")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_default();
            let power = v
                .get("power_db")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_default();
            Job::Spectrum { freqs, power }
        });
    }

    pub(super) fn spawn_bookmark_add(&mut self, name: String, freq_mhz: f64, mode: String) {
        self.spawn(move || async move {
            let _ = dispatch(Command::BookmarkAdd {
                name,
                freq_mhz,
                mode,
                notes: None,
            })
            .await;
            Job::Bookmarks(sdrcraft_core::bookmarks::load_bookmarks(
                &sdrcraft_core::bookmarks::default_bookmarks_path(),
            ))
        });
    }

    pub(super) fn spawn_bookmark_delete(&mut self, id: String) {
        self.spawn(move || async move {
            let _ = dispatch(Command::BookmarkDelete { id }).await;
            Job::Bookmarks(sdrcraft_core::bookmarks::load_bookmarks(
                &sdrcraft_core::bookmarks::default_bookmarks_path(),
            ))
        });
    }

    pub(super) fn spawn_bookmarks_export(&mut self) {
        self.spawn(move || async move { Job::Status(dispatch(Command::BookmarksExport).await) });
    }

    pub(super) fn spawn_decode_live(&mut self) {
        self.spawn(move || async move {
            Job::Decode(
                dispatch(Command::DecodeLive {
                    mode: "morse".to_string(),
                    tone_hz: Some(700.0),
                })
                .await,
            )
        });
    }

    pub(super) fn spawn_rsp_controls(&mut self) {
        let rf_notch = Some(self.rsp_rf_notch);
        let dab_notch = Some(self.rsp_dab_notch);
        let bias_t = Some(self.rsp_bias_t);
        let bandwidth_khz = Some(self.rsp_bw_khz);
        self.spawn(move || async move {
            Job::Status(
                dispatch(Command::RspControls {
                    rf_notch,
                    dab_notch,
                    bias_t,
                    bandwidth_khz,
                })
                .await,
            )
        });
    }

    pub(super) fn spawn_stations_search(&mut self, query: String, band: Option<String>) {
        self.spawn(move || async move {
            Job::Stations(
                dispatch(Command::StationsSearch {
                    query,
                    band,
                    country: None,
                })
                .await,
            )
        });
    }

    pub(super) fn spawn_schedule(&mut self, callsign: String, day: Option<String>) {
        self.spawn(move || async move {
            Job::Stations(dispatch(Command::StationsSchedule { callsign, day }).await)
        });
    }

    pub(super) fn spawn_online_search(&mut self, query: String) {
        self.spawn(move || async move {
            Job::Online(
                dispatch(Command::OnlineSearch {
                    query,
                    country: None,
                    language: None,
                    tag: None,
                    limit: 25,
                })
                .await,
            )
        });
    }

    pub(super) fn spawn_signal_id(&mut self, query: String) {
        self.spawn(move || async move {
            Job::Online(dispatch(Command::OnlineSignalId { query }).await)
        });
    }

    pub(super) fn spawn_gnuradio_health(&mut self) {
        self.spawn(|| async { Job::Gnuradio(dispatch(Command::GnuradioHealth).await) });
    }

    pub(super) fn spawn_gnuradio_start(&mut self, mhz: f64, mode: String) {
        self.spawn(move || async move {
            Job::Gnuradio(
                dispatch(Command::GnuradioStart {
                    mhz,
                    mode,
                    source: "rtl_tcp".to_string(),
                    host: None,
                    port: None,
                    gain: 20.0,
                })
                .await,
            )
        });
    }

    pub(super) fn spawn_gnuradio_stop(&mut self) {
        self.spawn(|| async { Job::Gnuradio(dispatch(Command::GnuradioStop).await) });
    }

    pub(super) fn spawn_chat(&mut self, prompt: String) {
        let provider = Some(self.llm_provider.clone());
        let model = Some(self.llm_model.clone());
        let base = if self.llm_base.trim().is_empty() {
            None
        } else {
            Some(self.llm_base.clone())
        };
        self.spawn(move || async move {
            // Key resolution happens here, off the UI thread (never on ui()).
            let key = vault::get(vault::LLM_API_KEY).ok().flatten().or_else(|| {
                std::env::var("LLM_API_KEY")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            });
            let resolved = sdrcraft_core::llm::resolve(provider, base, model, key);
            match resolved {
                Ok(spec) => {
                    let kind = match spec.kind {
                        sdrcraft_core::llm::Provider::Ollama => "ollama",
                        sdrcraft_core::llm::Provider::LmStudio => "lmstudio",
                        sdrcraft_core::llm::Provider::OpenAi => "openai",
                        sdrcraft_core::llm::Provider::Anthropic => "anthropic",
                        sdrcraft_core::llm::Provider::Custom => "custom",
                    };
                    let live_status = dispatch(Command::DeviceStatus).await;
                    let preprompt = sdrcraft_core::skills::build_chat_preprompt(&live_status);
                    let msgs = vec![
                        sdrcraft_core::llm::ChatMessage::system(preprompt),
                        sdrcraft_core::llm::ChatMessage::user(prompt),
                    ];
                    match sdrcraft_core::llm::chat(
                        Some(kind.to_string()),
                        Some(spec.base.clone()),
                        Some(spec.model.clone()),
                        spec.api_key.clone(),
                        msgs,
                    )
                    .await
                    {
                        Ok(reply) => Job::Chat(reply),
                        Err(e) => Job::Chat(format!("LLM error: {e}")),
                    }
                }
                Err(e) => Job::Chat(format!("LLM error: {e}")),
            }
        });
    }

    pub(super) fn spawn_chat_models(&mut self) {
        let provider = Some(self.llm_provider.clone());
        let base = if self.llm_base.trim().is_empty() {
            None
        } else {
            Some(self.llm_base.clone())
        };
        self.spawn(move || async move {
            match sdrcraft_core::llm::models(provider, base, None).await {
                Ok(models) => {
                    Job::ChatModels(serde_json::json!({ "success": true, "models": models }))
                }
                Err(e) => {
                    Job::ChatModels(serde_json::json!({ "success": false, "error": e.to_string() }))
                }
            }
        });
    }

    pub(super) fn spawn_vault_probe(&mut self) {
        self.spawn(|| async {
            let present = vault::get(vault::LLM_API_KEY).ok().flatten().is_some();
            Job::VaultStatus {
                line: if present {
                    "vault: API key stored".to_string()
                } else {
                    "vault: empty (session keys only)".to_string()
                },
                key_present: present,
            }
        });
    }

    pub(super) fn spawn_vault_save(&mut self, secret: String) {
        self.spawn(move || async move {
            let outcome = match vault::set(vault::LLM_API_KEY, secret.trim()) {
                Ok(()) => (
                    "vault: API key saved".to_string(),
                    vault::get(vault::LLM_API_KEY).ok().flatten().is_some(),
                ),
                Err(e) => (format!("vault: save failed ({e})"), false),
            };
            Job::VaultStatus {
                line: outcome.0,
                key_present: outcome.1,
            }
        });
    }

    pub(super) fn spawn_bridge_event(&mut self, title: String, summary: String) {
        self.spawn(move || async move {
            let summary = if summary.trim().is_empty() {
                None
            } else {
                Some(summary)
            };
            Job::Bridge(
                dispatch(Command::BridgeEvent {
                    title,
                    summary,
                    urgency: None,
                })
                .await,
            )
        });
    }

    pub(super) fn spawn_speak(&mut self, text: String) {
        self.spawn(
            move || async move { Job::Bridge(dispatch(Command::BridgeSpeak { text }).await) },
        );
    }

    // ----- persistence -----

    pub(super) fn save_fields(&self) {
        let page_idx = Page::all()
            .iter()
            .position(|p| *p == self.page)
            .unwrap_or(0);
        let doc = serde_json::json!({
            "dark_mode": self.dark_mode,
            "skin": self.skin.as_id(),
            "zoom": self.zoom_saved,
            "page": page_idx,
            "llm_provider": self.llm_provider,
            "llm_base": self.llm_base,
            "llm_model": self.llm_model,
        });
        if let Some(path) = ui_state_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(text) = serde_json::to_string_pretty(&doc) {
                let _ = std::fs::write(path, text);
            }
        }
    }

    pub(super) fn nav_button(&mut self, ui: &mut egui::Ui, page: Page) {
        let selected = self.page == page;
        if ui
            .selectable_label(selected, page.label())
            .on_hover_text(format!("Open {}", page.label()))
            .clicked()
        {
            self.page = page;
            self.save_fields();
            if page == Page::Overview && self.boot == LoadState::Loaded {
                self.spawn_boot();
            }
        }
    }
}
