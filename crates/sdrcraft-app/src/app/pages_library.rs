//! Station library, Tools, and Status pages.

use super::*;

impl SdrApp {
    pub(super) fn page_stations(&mut self, ui: &mut egui::Ui) {
        ui.heading("Stations");
        ui.small("Seeded database (11 stations) plus online lookup.");
        ui.horizontal(|ui| {
            field(
                ui,
                "Search",
                &mut self.stations_query,
                "name, callsign or country",
            );
            if ui.button("Search").clicked() {
                let band = if self.stations_band == "All" {
                    None
                } else {
                    Some(self.stations_band.clone())
                };
                self.spawn_stations_search(self.stations_query.clone(), band);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Band");
            egui::ComboBox::from_id_salt("stations_band")
                .selected_text(&self.stations_band)
                .show_ui(ui, |ui| {
                    for band in ["All", "LW", "MW", "SW", "VHF", "UHF"] {
                        ui.selectable_value(&mut self.stations_band, band.to_string(), band);
                    }
                });
        });
        if let Some(items) = self
            .stations_json
            .get("stations")
            .and_then(Value::as_array)
            .cloned()
        {
            ui.small(format!("{} station(s)", items.len()));
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .show(ui, |ui| {
                    for item in &items {
                        let name = str_field(item, "name");
                        let callsign = str_field(item, "callsign");
                        let mhz = item
                            .get("frequency_mhz")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0);
                        ui.horizontal(|ui| {
                            ui.strong(&name);
                            ui.small(format!("{callsign} | {mhz:.3} MHz"));
                            if ui.button("Tune").clicked() {
                                self.stations_detail = format!("{name} ({callsign})");
                                self.spawn_preset(callsign.clone());
                            }
                            if ui.button("Schedule").clicked() {
                                self.stations_detail = format!("{name} ({callsign})");
                                self.sched_callsign = callsign.clone();
                                self.spawn_schedule(callsign, None);
                            }
                        });
                    }
                });
        }
        ui.separator();
        if !self.stations_detail.is_empty() {
            ui.small(format!("Selected: {}", self.stations_detail));
        }
        ui.strong("Quick Presets");
        ui.horizontal_wrapped(|ui| {
            for preset in ["BBC LW", "ORF LW", "France Inter LW", "RTL LW"] {
                if ui.button(preset).clicked() {
                    self.spawn_preset(preset.to_string());
                }
            }
        });
        ui.separator();
        ui.strong("Program schedule");
        ui.horizontal(|ui| {
            field(ui, "Callsign", &mut self.sched_callsign, "e.g. BBC LW");
            field(ui, "Day", &mut self.sched_day, "optional, e.g. monday");
            if ui.button(self.tr("ui.stations.get_schedule")).clicked() {
                let day = if self.sched_day.trim().is_empty() {
                    None
                } else {
                    Some(self.sched_day.clone())
                };
                self.spawn_schedule(self.sched_callsign.clone(), day);
            }
        });
        if let Some(current) = self
            .sched_json
            .get("current_program")
            .and_then(Value::as_str)
        {
            ui.small(format!("Now playing: {current}"));
        }
        ui.separator();
        ui.strong("Manual tune");
        ui.horizontal(|ui| {
            field(
                ui,
                "Preset or frequency text",
                &mut self.preset_name,
                "callsign, name or LW key",
            );
            if ui.button("Tune").clicked() {
                self.spawn_preset(self.preset_name.clone());
            }
        });
        ui.separator();
        ui.strong("Online search (radio-browser.info)");
        ui.horizontal(|ui| {
            field(ui, "Query", &mut self.online_query, "e.g. jazz");
            if ui.button(self.tr("ui.stations.search_online")).clicked() {
                self.spawn_online_search(self.online_query.clone());
            }
        });
        if let Some(items) = self.online_json.get("stations").and_then(Value::as_array) {
            ui.small(format!("{} online result(s)", items.len()));
            for item in items.iter().take(8) {
                ui.small(format!(
                    "{} ({})",
                    str_field(item, "name"),
                    str_field(item, "country")
                ));
            }
        }
        ui.separator();
        ui.strong("Signal identification");
        ui.horizontal(|ui| {
            field(ui, "Signal", &mut self.signal_query, "e.g. AM, FM, FT8");
            if ui.button("Identify").clicked() {
                self.spawn_signal_id(self.signal_query.clone());
            }
        });
        if let Some(title) = self.signal_json.get("title").and_then(Value::as_str) {
            ui.small(format!(
                "{}: {}",
                title,
                str_field(&self.signal_json, "description")
            ));
        }
    }

    pub(super) fn page_tools(&mut self, ui: &mut egui::Ui) {
        ui.heading("Tools");
        ui.small("One click per operation group. Full surface: 43 MCP tools (38 ArtCraft + 5 legacy aliases).");
        ui.add_space(6.0);
        egui::Grid::new("tools_grid")
            .num_columns(2)
            .spacing([12.0, 12.0])
            .show(ui, |ui| {
                card_frame(ui, |ui| {
                    ui.set_min_width(280.0);
                    ui.strong("Device");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(self.tr("ui.tools.list_devices")).clicked() {
                            self.spawn_devices();
                        }
                        if ui.button("Status").clicked() {
                            self.spawn_status();
                        }
                        if ui.button("Health").clicked() {
                            self.spawn_health();
                        }
                        if ui.button(self.tr("ui.tools.mock_on")).clicked() {
                            self.spawn_mock(Some(true));
                            self.spawn_devices();
                        }
                        if ui.button(self.tr("ui.tools.mock_off")).clicked() {
                            self.spawn_mock(Some(false));
                            self.spawn_devices();
                        }
                    });
                });
                card_frame(ui, |ui| {
                    ui.set_min_width(280.0);
                    ui.strong("Spectrum & Stream");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(self.tr("ui.tools.get_spectrum")).clicked() {
                            self.spawn_spectrum();
                        }
                        if ui.button(self.tr("ui.tools.ws_start")).clicked() {
                            let tx = self.tx.clone();
                            self.rt.spawn(async move {
                                let _ = tx.send(Job::Status(
                                    dispatch(Command::SpectrumWsStart {
                                        host: "127.0.0.1".to_string(),
                                        port: 8765,
                                    })
                                    .await,
                                ));
                            });
                            self.pending += 1;
                        }
                        if ui.button(self.tr("ui.tools.ws_stop")).clicked() {
                            let tx = self.tx.clone();
                            self.rt.spawn(async move {
                                let _ =
                                    tx.send(Job::Status(dispatch(Command::SpectrumWsStop).await));
                            });
                            self.pending += 1;
                        }
                        if ui.button(self.tr("ui.tools.ws_status")).clicked() {
                            let tx = self.tx.clone();
                            self.rt.spawn(async move {
                                let _ =
                                    tx.send(Job::Status(dispatch(Command::SpectrumWsStatus).await));
                            });
                            self.pending += 1;
                        }
                        if ui.button(self.tr("ui.tools.audio_status")).clicked() {
                            let tx = self.tx.clone();
                            self.rt.spawn(async move {
                                let _ = tx
                                    .send(Job::Audio(dispatch(Command::SpectrumAudioStatus).await));
                            });
                            self.pending += 1;
                        }
                    });
                });
                ui.end_row();
                card_frame(ui, |ui| {
                    ui.set_min_width(280.0);
                    ui.strong("Stations & Decoders");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(self.tr("ui.tools.search_bbc")).clicked() {
                            self.spawn_stations_search("BBC".to_string(), None);
                        }
                        if ui.button(self.tr("ui.tools.lw_band")).clicked() {
                            self.spawn_stations_search(String::new(), Some("LW".to_string()));
                        }
                        if ui.button(self.tr("ui.tools.db_stats")).clicked() {
                            let tx = self.tx.clone();
                            self.rt.spawn(async move {
                                let _ =
                                    tx.send(Job::Stations(dispatch(Command::StationsStats).await));
                            });
                            self.pending += 1;
                        }
                        if ui.button(self.tr("ui.tools.copy_tapes")).clicked() {
                            self.spawn_decode();
                        }
                    });
                });
                card_frame(ui, |ui| {
                    ui.set_min_width(280.0);
                    ui.strong("GNU Radio Sidecar");
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Mode");
                        egui::ComboBox::from_id_salt("gnuradio_mode")
                            .selected_text(&self.gnuradio_mode)
                            .show_ui(ui, |ui| {
                                for mode in ["fm", "am", "usb", "lsb"] {
                                    ui.selectable_value(
                                        &mut self.gnuradio_mode,
                                        mode.to_string(),
                                        mode.to_uppercase(),
                                    );
                                }
                            });
                        let demod_speed = if self.gnuradio_mhz < 30.0 { 0.001 } else { 0.5 };
                        ui.add(
                            egui::DragValue::new(&mut self.gnuradio_mhz)
                                .speed(demod_speed)
                                .range(0.5..=1766.0),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(self.tr("ui.tools.sidecar_health")).clicked() {
                            self.spawn_gnuradio_health();
                        }
                        if ui.button(self.tr("ui.tools.start_demod")).clicked() {
                            self.spawn_gnuradio_start(
                                self.gnuradio_mhz,
                                self.gnuradio_mode.clone(),
                            );
                        }
                        if ui.button(self.tr("ui.tools.demod_status")).clicked() {
                            let tx = self.tx.clone();
                            self.rt.spawn(async move {
                                let _ =
                                    tx.send(Job::Gnuradio(dispatch(Command::GnuradioStatus).await));
                            });
                            self.pending += 1;
                        }
                        if ui.button(self.tr("ui.tools.stop_demod")).clicked() {
                            self.spawn_gnuradio_stop();
                        }
                    });
                });
                ui.end_row();
            });
        ui.separator();
        card_frame(ui, |ui| {
            ui.strong("Active Capabilities");
            ui.small("43 MCP tools over stdio: sdr.* device/spectrum/stations/online/gnuradio/decode, bridge.*, llm.*, plus legacy sdr_device/sdr_spectrum/sdr_stations/sdr_online/sdr_gnuradio aliases.");
            ui.small("RX-only binary: there is no transmit path by construction.");
        });
    }

    pub(super) fn page_status(&mut self, ui: &mut egui::Ui) {
        ui.heading("Status");
        ui.small("Live telemetry from sdrcraft-core (in-process, zero ports).");
        if ui.button(self.tr("ui.status.refresh_telemetry")).clicked() {
            self.spawn_boot();
        }
        let mock = self
            .devices_json
            .get("mock_mode")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let rtl = self
            .health_json
            .get("rtl_tcp")
            .and_then(|v| v.get("reachable"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let sidecar = self
            .health_json
            .get("gnuradio_sidecar")
            .and_then(|v| v.get("reachable"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        ui.horizontal_wrapped(|ui| {
            card_frame(ui, |ui| {
                ui.strong("RTL-SDR");
                status_pill(ui, if mock { "Mock IQ" } else { "Hardware" }, !mock, mock);
                ui.small(format!("rtl_tcp reachable: {rtl}"));
            });
            card_frame(ui, |ui| {
                ui.strong("GNU Radio sidecar");
                status_pill(
                    ui,
                    if sidecar { "Online" } else { "Offline" },
                    sidecar,
                    false,
                );
                ui.small(self.tr("ui.status.demod_service"));
            });
            card_frame(ui, |ui| {
                ui.strong("Mock IQ");
                status_pill(ui, if mock { "Active" } else { "Off" }, !mock, mock);
                ui.small(self.tr("ui.status.synthetic_stream"));
            });
            card_frame(ui, |ui| {
                ui.strong("Activity");
                status_pill(
                    ui,
                    &format!("{} jobs pending", self.pending),
                    self.pending == 0,
                    self.pending > 0,
                );
                ui.small(&self.status_line);
            });
        });
        ui.separator();
        card_frame(ui, |ui| {
            ui.strong("Health Check Details");
            ui.monospace(&self.raw);
        });
    }
}

pub(super) fn str_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

// ---------------------------------------------------------------------------
// Parity tests: goldens + tofu guard
