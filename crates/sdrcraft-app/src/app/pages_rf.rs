//! RF domain pages (Listen, Spectrum, Waterfall) and canvas renderers.

use super::*;

impl SdrApp {
    pub(super) fn demo_banner(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            status_pill(ui, "Demo data - no dongle required", false, true);
            ui.small("Synthetic IQ drives spectrum, waterfall and scan.");
        });
    }

    pub(super) fn open_listen(&mut self, mhz: f64) {
        self.tune_mhz = mhz;
        self.spawn_tune(mhz);
        self.spawn_spectrum();
        self.page = Page::Spectrum;
    }

    pub(super) fn page_overview(&mut self, ui: &mut egui::Ui) {
        ui.heading(self.tr("ui.listen.what_you_hear"));
        ui.label("A notebook, the stick, and the whip from the box will find a few strong FM stations and then look empty. That is the antenna and the band. Pick one. The stick tunes there and the spectrum opens. No dongle: mock data still draws.");
        ui.horizontal_wrapped(|ui| {
            if listen_card(
                ui,
                "FM broadcast",
                "88-108 MHz",
                "A few loud local stations on the whip. Extend it and move the stick to a window.",
                "Tune 98 MHz",
                EMERALD,
            ) {
                self.scan_start = 88.0;
                self.scan_end = 108.0;
                self.scan_step = 0.2;
                self.open_listen(98.0);
            }
            if listen_card(
                ui,
                "Airband",
                "118-137 MHz",
                "Aircraft and towers, still plain AM. Some countries treat this as non-public. A vertical whip helps.",
                "Tune 125 MHz",
                SKY,
            ) {
                self.open_listen(125.0);
            }
            if listen_card(
                ui,
                "Aircraft beacons",
                "1090 MHz",
                "ADS-B. The short whip is finally about the right length. You see the carriers here.",
                "Tune 1090 MHz",
                AMBER,
            ) {
                self.open_listen(1090.0);
            }
            if listen_card(
                ui,
                "Amateur 2 m",
                "144-146 MHz",
                "Hams, in the clear, on a vertical. This build only receives.",
                "Tune 145.5 MHz",
                VIOLET,
            ) {
                self.open_listen(145.5);
            }
            if listen_card(
                ui,
                "Text beacons",
                "144.800 MHz",
                "APRS in Europe: slow public text and positions, meant to be read. Tune shows the bursts. The button below copies a practice frame, not the air.",
                "Tune 144.8 MHz",
                EMERALD,
            ) {
                self.help_tab = 7;
                self.open_listen(144.8);
            }
            if listen_card(
                ui,
                "Morse and teletype",
                "CW and RTTY",
                "The decoders copy a practice tape. Live letters need the stick's audio, which is not in the window yet.",
                "Copy a tape",
                AMBER,
            ) {
                self.help_tab = 7;
                self.spawn_decode();
            }
            if listen_card(
                ui,
                "Medium wave",
                "0.5-1.7 MHz",
                "AM broadcast. An RTL-SDR Blog v4 hears this. A plain R820T2 stick does not. Night is louder.",
                "Tune 0.909 MHz",
                ACCENT,
            ) {
                self.open_listen(0.909);
            }
            if listen_card(
                ui,
                "Shortwave",
                "3-30 MHz",
                "Same v4 path as medium wave. The whip is still deaf here. A wire is the antenna.",
                "Tune 5.975 MHz",
                ACCENT,
            ) {
                self.open_listen(5.975);
            }
            if listen_card(
                ui,
                "Longwave",
                "0.15-0.28 MHz",
                "Below 0.5 MHz on the stick. A Ham It Up adds 125 MHz: BBC 198 kHz is tuned as 125.198, AM.",
                "Tune 125.198",
                SKY,
            ) {
                self.gnuradio_mode = "am".to_string();
                self.gnuradio_mhz = 125.198;
                self.open_listen(125.198);
            }
            if listen_card(
                ui,
                "Police chatter",
                "Mostly gone",
                "The movie version is analog FM. European police voice is encrypted TETRA. This app does not decode it.",
                "Read why",
                RED,
            ) {
                self.help_tab = 6;
                self.page = Page::Help;
            }
            if listen_card(
                ui,
                "Terrestrial TV",
                "About 470-694 MHz",
                "Digital only. You may see a wide hump. This stick cannot turn it into a picture.",
                "Look at 490 MHz",
                SLATE,
            ) {
                self.help_tab = 6;
                self.open_listen(490.0);
            }
        });
        ui.separator();
        ui.strong("Decoders (Practice Modem)");
        ui.small("Practice tapes and custom text round-trip. Nothing on the air is copied until live stick audio is wired.");
        ui.horizontal_wrapped(|ui| {
            if ui.button(self.tr("ui.listen.copy_modes")).clicked() {
                self.spawn_decode();
            }
            egui::ComboBox::from_id_salt("decode_mode")
                .selected_text(self.decode_mode.to_uppercase())
                .show_ui(ui, |ui| {
                    for mode in ["morse", "rtty", "aprs"] {
                        ui.selectable_value(
                            &mut self.decode_mode,
                            mode.to_string(),
                            mode.to_uppercase(),
                        );
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut self.decode_input)
                    .desired_width(180.0)
                    .hint_text("e.g. CQ DE OE1ABC"),
            );
            if ui.button(self.tr("ui.listen.encode_decode")).clicked() {
                let mode = self.decode_mode.clone();
                let text = self.decode_input.clone();
                self.spawn_decode_text(mode, text);
            }
            if ui.button(self.tr("ui.listen.decode_live")).clicked() {
                self.spawn_decode_live();
            }
        });
        if !self.decode_report.is_empty() {
            ui.label(&self.decode_report);
        }
        ui.separator();
        self.demo_banner(ui);
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Live status");
            if ui.button("Refresh").clicked() {
                self.spawn_boot();
            }
        });
        ui.small("Refreshes on demand (legacy auto-refreshed every 5 seconds)");
        let hw = self
            .devices_json
            .get("devices")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        let mock = self
            .devices_json
            .get("mock_mode")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        ui.horizontal_wrapped(|ui| {
            card_frame(ui, |ui| {
                hero_kpi(
                    ui,
                    "RTL-SDR",
                    if hw > 0 && !mock {
                        "Detected"
                    } else if mock {
                        "Mock"
                    } else {
                        "Not found"
                    },
                    SKY,
                );
                ui.small(format!("{hw} device(s)"));
            });
            card_frame(ui, |ui| {
                let online = self
                    .health_json
                    .get("gnuradio_sidecar")
                    .and_then(|v| v.get("reachable"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                hero_kpi(
                    ui,
                    "GNU Radio",
                    if online { "Online" } else { "Offline" },
                    VIOLET,
                );
                ui.small(self.tr("ui.listen.demod_sidecar"));
            });
            card_frame(ui, |ui| {
                let mhz = self
                    .status_json
                    .get("device")
                    .and_then(|v| v.get("center_freq"))
                    .and_then(Value::as_f64)
                    .map(|hz| hz / 1e6)
                    .unwrap_or(227.0);
                hero_kpi(ui, "Center Freq", &format!("{mhz:.1} MHz"), EMERALD);
                ui.small(self.tr("ui.listen.retune_hint"));
            });
            card_frame(ui, |ui| {
                hero_kpi(ui, "MCP Bridge", "Online", ACCENT);
                ui.small(self.tr("ui.listen.tools_in_process"));
            });
        });
    }

    pub(super) fn page_spectrum(&mut self, ui: &mut egui::Ui) {
        let tune_lo = if self.front_rsp { 0.001 } else { 0.5 };
        let tune_hi = if self.front_rsp { 2000.0 } else { 1766.0 };

        // Top RF Instrument Bar: Segmented VFO + Live S-Meter
        let peak_db = spectrum_peak(&self.spectrum_freqs, &self.spectrum_power)
            .map(|(db, _)| db)
            .unwrap_or(-95.0);
        let noise_floor_db = panadapter::estimate_noise_floor(&self.spectrum_power);
        ui.horizontal_wrapped(|ui| {
            if let Some(new_mhz) = panadapter::draw_vfo_readout(ui, self.tune_mhz, tune_lo, tune_hi)
            {
                self.tune_mhz = new_mhz;
                self.spawn_tune(new_mhz);
                self.spawn_spectrum();
            }
            panadapter::draw_s_meter(ui, peak_db, noise_floor_db);
        });
        ui.add_space(4.0);

        // Sweep, Peak Hold, Band Plan, Colormap & Dynamic Range Bar
        ui.horizontal_wrapped(|ui| {
            if ui.button(self.tr("ui.spectrum.refresh")).clicked() {
                self.spawn_spectrum();
            }
            let sweep_label = if self.live_sweep {
                self.tr("ui.panadapter.stop_sweep")
            } else {
                self.tr("ui.panadapter.start_sweep")
            };
            if ui.button(sweep_label).clicked() {
                self.live_sweep = !self.live_sweep;
                if self.live_sweep {
                    self.last_sweep = std::time::Instant::now();
                    self.spawn_spectrum();
                }
            }
            let peak_lbl = self.tr("ui.panadapter.peak_hold");
            ui.checkbox(&mut self.show_peak_hold, peak_lbl);
            if ui
                .small_button(self.tr("ui.panadapter.clear_peak"))
                .clicked()
            {
                self.peak_hold.clear();
            }
            let band_lbl = self.tr("ui.panadapter.band_plan");
            ui.checkbox(&mut self.show_band_plan, band_lbl);

            // Colormap selector
            egui::ComboBox::from_id_salt("wf_colormap")
                .selected_text(self.colormap.label())
                .width(96.0)
                .show_ui(ui, |ui| {
                    for map in panadapter::WaterfallColormap::ALL {
                        if ui
                            .selectable_value(&mut self.colormap, *map, map.label())
                            .changed()
                        {
                            self.wf_dirty = true;
                        }
                    }
                });

            ui.small("dB:");
            if ui
                .add(
                    egui::DragValue::new(&mut self.wf_min_db)
                        .speed(1.0)
                        .range(-130.0..=-20.0)
                        .suffix(" min"),
                )
                .changed()
            {
                self.wf_dirty = true;
            }
            if ui
                .add(
                    egui::DragValue::new(&mut self.wf_max_db)
                        .speed(1.0)
                        .range(-80.0..=10.0)
                        .suffix(" max"),
                )
                .changed()
            {
                self.wf_dirty = true;
            }
            if ui
                .small_button(self.tr("ui.panadapter.auto_range"))
                .clicked()
            {
                let nf = panadapter::estimate_noise_floor(&self.spectrum_power) as f32;
                let pk = peak_db as f32;
                self.wf_min_db = (nf - 8.0).clamp(-130.0, -30.0);
                self.wf_max_db = (pk + 10.0).max(self.wf_min_db + 25.0).min(10.0);
                self.wf_dirty = true;
            }
        });

        // Quick Tune, Passband & Step Row
        ui.horizontal_wrapped(|ui| {
            ui.small("Bands:");
            for (label, mhz, pb_khz) in [
                ("98.0 FM", 98.0, 150.0),
                ("125.0 Air", 125.0, 10.0),
                ("144.8 APRS", 144.8, 12.5),
                ("145.5 2m", 145.5, 12.5),
                ("446.0 PMR", 446.00625, 12.5),
                ("1090 ADS-B", 1090.0, 200.0),
                ("7.074 FT8", 7.074, 2.7),
                ("14.074 FT8", 14.074, 2.7),
                ("5.975 SW", 5.975, 10.0),
            ] {
                if ui.small_button(label).clicked() {
                    self.tune_mhz = mhz;
                    self.passband_khz = pb_khz;
                    self.spawn_tune(mhz);
                    self.spawn_spectrum();
                }
            }
            ui.separator();
            ui.small("Mode:");
            for (label, mode_id, khz) in [
                ("WFM", "wfm", 150.0),
                ("NFM", "nfm", 12.5),
                ("AM", "am", 10.0),
                ("USB", "usb", 2.7),
                ("LSB", "lsb", 2.7),
                ("CW", "cw", 0.5),
            ] {
                if ui
                    .selectable_label(self.dsp_mode == mode_id, label)
                    .clicked()
                {
                    self.dsp_mode = mode_id.to_string();
                    self.passband_khz = khz;
                    self.spawn_dsp_config();
                }
            }
            ui.separator();
            ui.small("SQL:");
            if ui
                .add(
                    egui::DragValue::new(&mut self.squelch_db)
                        .speed(1.0)
                        .range(-120.0..=0.0)
                        .suffix(" dB"),
                )
                .changed()
            {
                self.spawn_dsp_config();
            }
            ui.small("AGC:");
            for agc in ["off", "fast", "medium", "slow"] {
                if ui.selectable_label(self.agc_mode == agc, agc).clicked() {
                    self.agc_mode = agc.to_string();
                    self.spawn_dsp_config();
                }
            }
            ui.separator();
            if ui.small_button(self.tr("ui.dsp.rec_wav")).clicked() {
                self.spawn_record_snapshot("wav");
            }
            if ui.small_button(self.tr("ui.dsp.rec_sigmf")).clicked() {
                self.spawn_record_snapshot("sigmf");
            }
            ui.separator();
            ui.small("Step:");
            for (label, khz) in [
                ("1k", 1.0),
                ("5k", 5.0),
                ("12.5k", 12.5),
                ("25k", 25.0),
                ("100k", 100.0),
            ] {
                if ui
                    .selectable_label((self.tune_step_khz - khz).abs() < 0.05, label)
                    .clicked()
                {
                    self.tune_step_khz = khz;
                }
            }
        });

        // Sync GPU waterfall texture when rows/colormap/range changed
        if self.wf_dirty {
            panadapter::sync_waterfall_texture(
                ui.ctx(),
                &mut self.wf_texture,
                &self.waterfall_rows,
                self.colormap,
                self.wf_min_db,
                self.wf_max_db,
            );
            self.wf_dirty = false;
        }

        // Unified Interactive Panadapter (Spectrum + Synchronized GPU Waterfall)
        if let Some(new_mhz) = panadapter::draw_panadapter(
            ui,
            &self.spectrum_freqs,
            &self.spectrum_power,
            &self.peak_hold,
            self.show_peak_hold,
            self.show_band_plan,
            self.tune_mhz,
            self.passband_khz,
            self.tune_step_khz,
            tune_lo,
            tune_hi,
            self.wf_min_db,
            self.wf_max_db,
            self.wf_texture.as_ref(),
            self.waterfall_rows.len(),
        ) {
            self.tune_mhz = new_mhz;
            self.spawn_tune(new_mhz);
            self.spawn_spectrum();
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(self.tr("ui.spectrum.center_freq"));
            let tune_speed = if self.tune_mhz < 30.0 { 0.001 } else { 0.5 };
            ui.add(
                egui::DragValue::new(&mut self.tune_mhz)
                    .speed(tune_speed)
                    .range(tune_lo..=tune_hi),
            );
            if ui.button("Tune").clicked() {
                self.spawn_tune(self.tune_mhz);
            }
            if ui.button(self.tr("ui.spectrum.use_rsp1b")).clicked() {
                self.spawn_front("rsp1b");
            }
            if ui.button(self.tr("ui.spectrum.use_rtl")).clicked() {
                self.spawn_front("rtl");
            }
            ui.small(if self.front_rsp {
                "RSP1B: 0.001-2000 MHz, 16-bit, helper on port 1235"
            } else {
                "RTL stick: 0.5-1766 MHz"
            });
        });
        ui.horizontal(|ui| {
            let gain_auto_lbl = self.tr("ui.spectrum.gain_auto");
            ui.checkbox(&mut self.gain_auto, gain_auto_lbl);
            if !self.gain_auto {
                ui.add(
                    egui::DragValue::new(&mut self.gain_db)
                        .speed(0.5)
                        .range(0.0..=49.6),
                );
            }
            if ui.button(self.tr("ui.spectrum.set_gain")).clicked() {
                let gain = if self.gain_auto {
                    "auto".to_string()
                } else {
                    format!("{}", self.gain_db)
                };
                self.spawn_gain(gain);
            }
        });
        if self.front_rsp {
            ui.horizontal_wrapped(|ui| {
                ui.strong("RSP1B:");
                let rf_lbl = self.tr("ui.rsp.rf_notch");
                if ui.checkbox(&mut self.rsp_rf_notch, rf_lbl).changed() {
                    self.spawn_rsp_controls();
                }
                let dab_lbl = self.tr("ui.rsp.dab_notch");
                if ui.checkbox(&mut self.rsp_dab_notch, dab_lbl).changed() {
                    self.spawn_rsp_controls();
                }
                let bt_lbl = self.tr("ui.rsp.bias_t");
                if ui.checkbox(&mut self.rsp_bias_t, bt_lbl).changed() {
                    self.spawn_rsp_controls();
                }
                ui.small("IF BW:");
                for bw in [200u32, 600, 1536, 5000, 8000] {
                    if ui
                        .selectable_label(self.rsp_bw_khz == bw, format!("{bw}k"))
                        .clicked()
                    {
                        self.rsp_bw_khz = bw;
                        self.spawn_rsp_controls();
                    }
                }
            });
        }
        ui.separator();
        ui.strong("Frequency scan");
        ui.horizontal_wrapped(|ui| {
            ui.small("Presets:");
            for (name, s, e, st) in [
                ("FM", 87.5, 108.0, 0.25),
                ("Airband", 118.0, 137.0, 0.25),
                ("2m Ham", 144.0, 146.0, 0.05),
                ("PMR446", 446.0, 446.2, 0.0125),
            ] {
                if ui.small_button(name).clicked() {
                    self.scan_start = s;
                    self.scan_end = e;
                    self.scan_step = st;
                    self.spawn_scan(s, e, st);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Start");
            ui.add(egui::DragValue::new(&mut self.scan_start).speed(1.0));
            ui.label("End");
            ui.add(egui::DragValue::new(&mut self.scan_end).speed(1.0));
            ui.label("Step");
            ui.add(egui::DragValue::new(&mut self.scan_step).speed(0.1));
            if ui.button("Scan").clicked() {
                self.spawn_scan(self.scan_start, self.scan_end, self.scan_step);
            }
        });
        ui.small("Max 100 steps; 0.1 s dwell per step; click any peak to tune directly.");
        if let Some(results) = self
            .scan_json
            .get("scan_results")
            .and_then(Value::as_array)
            .cloned()
        {
            ui.small(format!("{} step(s)", results.len()));
            for row in results.iter().take(12) {
                let freq = row
                    .get("frequency_mhz")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let db = row.get("peak_db").and_then(Value::as_f64).unwrap_or(0.0);
                ui.horizontal(|ui| {
                    if ui.small_button(format!("{freq:.3} MHz")).clicked() {
                        self.tune_mhz = freq;
                        self.spawn_tune(freq);
                        self.spawn_spectrum();
                    }
                    ui.monospace(format!("{db:.1} dB"));
                });
            }
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong("Recordings");
            if ui.small_button(self.tr("ui.recordings.refresh")).clicked() {
                self.spawn_list_recordings();
            }
        });
        if let Some(items) = self
            .recordings_json
            .get("recordings")
            .and_then(Value::as_array)
            .cloned()
        {
            if items.is_empty() {
                ui.small("No recordings yet - click Rec WAV or Rec SigMF above.");
            } else {
                for item in items.iter().take(8) {
                    let name = item.get("name").and_then(Value::as_str).unwrap_or("");
                    let kind = item.get("kind").and_then(Value::as_str).unwrap_or("");
                    let path = item.get("path").and_then(Value::as_str).unwrap_or("");
                    let kb = item.get("bytes").and_then(Value::as_u64).unwrap_or(0) / 1024;
                    ui.horizontal(|ui| {
                        ui.monospace(format!("{name} ({kb} KB)"));
                        if kind == "sigmf"
                            && ui
                                .small_button(self.tr("ui.recordings.load_sigmf"))
                                .clicked()
                        {
                            self.spawn_load_sigmf(path.to_string());
                        }
                    });
                }
            }
        }
    }

    pub(super) fn page_waterfall(&mut self, ui: &mut egui::Ui) {
        ui.heading("Waterfall");
        ui.small("GPU-textured scrolling signal history, newest at the top (up to 200 rows).");
        ui.horizontal_wrapped(|ui| {
            if ui.button(self.tr("ui.waterfall.refresh_row")).clicked() {
                self.spawn_spectrum();
            }
            let sweep_label = if self.live_sweep {
                self.tr("ui.panadapter.stop_sweep")
            } else {
                self.tr("ui.panadapter.start_sweep")
            };
            if ui.button(sweep_label).clicked() {
                self.live_sweep = !self.live_sweep;
                if self.live_sweep {
                    self.last_sweep = std::time::Instant::now();
                    self.spawn_spectrum();
                }
            }
            if ui.button("Clear").clicked() {
                self.waterfall_rows.clear();
                self.wf_dirty = true;
            }
            egui::ComboBox::from_id_salt("wf_page_colormap")
                .selected_text(self.colormap.label())
                .width(96.0)
                .show_ui(ui, |ui| {
                    for map in panadapter::WaterfallColormap::ALL {
                        if ui
                            .selectable_value(&mut self.colormap, *map, map.label())
                            .changed()
                        {
                            self.wf_dirty = true;
                        }
                    }
                });
            ui.small(format!("{} rows", self.waterfall_rows.len()));
        });
        if self.wf_dirty {
            panadapter::sync_waterfall_texture(
                ui.ctx(),
                &mut self.wf_texture,
                &self.waterfall_rows,
                self.colormap,
                self.wf_min_db,
                self.wf_max_db,
            );
            self.wf_dirty = false;
        }
        let width = ui.available_width().max(320.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 420.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 6.0, egui::Color32::from_rgb(4, 7, 14));
        if let (Some(tex), true) = (self.wf_texture.as_ref(), !self.waterfall_rows.is_empty()) {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            p.image(tex.id(), rect.shrink(2.0), uv, egui::Color32::WHITE);
        } else {
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "No rows yet - click Refresh or Start Live Sweep",
                egui::FontId::monospace(12.0),
                SLATE,
            );
        }
    }
}

pub(super) fn spectrum_peak(freqs: &[f64], power: &[f64]) -> Option<(f64, f64)> {
    if freqs.len() != power.len() || power.is_empty() {
        return None;
    }
    let mut best = 0usize;
    for (i, p) in power.iter().enumerate() {
        if *p > power[best] {
            best = i;
        }
    }
    Some((power[best], freqs[best]))
}

/// Spectrum polyline + dB grid + area fill + peak marker + hover crosshair.
#[cfg(test)]
pub(super) fn spectrum_canvas(ui: &mut egui::Ui, freqs: &[f64], power: &[f64]) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(200.0), 220.0),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, egui::Color32::from_rgb(4, 10, 24));
    painter.rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(1.0, egui::Color32::from_rgb(30, 58, 95)),
        egui::StrokeKind::Inside,
    );
    let min_db = -120.0;
    let max_db = 0.0;
    let grid_stroke = egui::Stroke::new(
        1.0,
        egui::Color32::from_rgba_unmultiplied(148, 163, 184, 30),
    );
    for db_tick in [-20.0f32, -40.0, -60.0, -80.0, -100.0] {
        let v = 1.0 - (db_tick - min_db as f32) / (max_db as f32 - min_db as f32);
        let y = rect.top() + v * rect.height();
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            grid_stroke,
        );
        painter.text(
            egui::pos2(rect.left() + 6.0, y - 2.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{db_tick:.0} dB"),
            egui::FontId::monospace(10.0),
            SLATE,
        );
    }
    let center_x = rect.center().x;
    painter.line_segment(
        [
            egui::pos2(center_x, rect.top()),
            egui::pos2(center_x, rect.bottom()),
        ],
        grid_stroke,
    );

    if freqs.len() != power.len() || power.len() < 2 {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No spectrum yet - Refresh spectrum",
            egui::FontId::monospace(13.0),
            SLATE,
        );
        return;
    }
    let n = power.len();
    let to_pos = |i: usize| {
        let t = i as f32 / (n - 1) as f32;
        let db = power[i].clamp(min_db, max_db) as f32;
        let v = 1.0 - (db - min_db as f32) / (max_db as f32 - min_db as f32);
        egui::pos2(
            rect.left() + t * rect.width(),
            rect.top() + v * rect.height(),
        )
    };
    let fill_color = egui::Color32::from_rgba_unmultiplied(56, 189, 248, 28);
    let mut prev = to_pos(0);
    for i in 1..n {
        let next = to_pos(i);
        if i % 4 == 0 {
            let strip = egui::Rect::from_min_max(
                egui::pos2(prev.x, prev.y.min(next.y)),
                egui::pos2(next.x + 1.0, rect.bottom()),
            );
            painter.rect_filled(strip, 0.0, fill_color);
        }
        painter.line_segment([prev, next], egui::Stroke::new(1.4, SKY));
        prev = next;
    }
    if let Some((peak_db, peak_hz)) = spectrum_peak(freqs, power) {
        let t = if freqs.len() > 1 {
            let f0 = freqs[0];
            let f1 = freqs[freqs.len() - 1];
            ((peak_hz - f0) / (f1 - f0).max(1.0)).clamp(0.0, 1.0) as f32
        } else {
            0.5
        };
        let v = 1.0 - ((peak_db.clamp(min_db, max_db) as f32 - min_db as f32) / 120.0);
        let pos = egui::pos2(
            rect.left() + t * rect.width(),
            rect.top() + v * rect.height(),
        );
        painter.circle_filled(pos, 4.0, AMBER);
        painter.text(
            pos + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{peak_db:.1} dB"),
            egui::FontId::monospace(12.0),
            AMBER,
        );
    }
    if let Some(hover) = response.hover_pos() {
        if rect.contains(hover) {
            let t = ((hover.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let idx = ((t * (n - 1) as f32).round() as usize).min(n - 1);
            let hz = freqs[idx];
            let db = power[idx];
            let cross = egui::Stroke::new(
                1.0,
                egui::Color32::from_rgba_unmultiplied(245, 158, 11, 120),
            );
            painter.line_segment(
                [
                    egui::pos2(hover.x, rect.top()),
                    egui::pos2(hover.x, rect.bottom()),
                ],
                cross,
            );
            painter.text(
                egui::pos2(rect.right() - 8.0, rect.top() + 8.0),
                egui::Align2::RIGHT_TOP,
                format!("{:+.1} kHz  {db:.1} dB", hz / 1e3),
                egui::FontId::monospace(11.0),
                AMBER,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// RSP1B helper launcher
// ---------------------------------------------------------------------------

pub(super) async fn ensure_rsp_helper() -> Result<(), String> {
    if rsp_port_open() {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| format!("cannot find this program: {e}"))?;
    let dir = exe
        .parent()
        .ok_or_else(|| "this program has no folder".to_string())?;
    let helper = dir.join("sdrcraft-rsp.exe");
    if !helper.exists() {
        return Err(
            "sdrcraft-rsp.exe is not next to SDRCraft. Build the workspace so the RSP1B helper is produced."
                .to_string(),
        );
    }
    let mut cmd = std::process::Command::new(&helper);
    cmd.stderr(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("could not start the RSP1B helper: {e}"))?;
    for _ in 0..40 {
        if rsp_port_open() {
            return Ok(());
        }
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("RSP1B helper wait failed: {e}"))?
        {
            let mut err = String::new();
            if let Some(mut stderr) = child.stderr.take() {
                use std::io::Read;
                let _ = stderr.read_to_string(&mut err);
            }
            let detail = err.trim();
            if detail.is_empty() {
                return Err(format!("RSP1B helper exited ({status})"));
            }
            return Err(detail.to_string());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err("RSP1B helper did not open port 1235. Install SDRconnect so sdrplay_api.dll and its service are present.".to_string())
}

pub(super) fn rsp_port_open() -> bool {
    let addr = format!("127.0.0.1:{}", sdrcraft_core::rsp_tcp::DEFAULT_PORT);
    std::net::TcpStream::connect_timeout(
        &addr
            .parse()
            .unwrap_or(std::net::SocketAddr::from(([127, 0, 0, 1], 1235))),
        std::time::Duration::from_millis(200),
    )
    .is_ok()
}
