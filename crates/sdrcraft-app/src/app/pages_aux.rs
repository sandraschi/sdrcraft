//! App Hub, AI Command, Help, Settings, Logs, and Raw JSON pages.

use super::*;

impl SdrApp {
    pub(super) fn page_apphub(&mut self, ui: &mut egui::Ui) {
        ui.heading(self.tr("ui.page.app_hub"));
        ui.small(
            "Adopted targets plus fleet bridge quick-send (blueprint Crossconnect lives here).",
        );
        card_frame(ui, |ui| {
            ui.strong("Fleet Registry");
            if self.registry.devices.is_empty() {
                ui.small("No adopted targets yet.");
            }
            for dev in &self.registry.devices {
                ui.small(format!(
                    "{} · {}:{} ({})",
                    dev.label,
                    dev.ip,
                    dev.port.unwrap_or(0),
                    dev.kind
                ));
            }
            ui.separator();
            ui.horizontal(|ui| {
                field(ui, "Host", &mut self.adopt_host, "rtl_tcp host");
                field(ui, "Port", &mut self.adopt_port, "e.g. 1234");
            });
            ui.horizontal(|ui| {
                ui.label("Kind");
                egui::ComboBox::from_id_salt("adopt_kind")
                    .selected_text(&self.adopt_kind)
                    .show_ui(ui, |ui| {
                        for kind in ["rtl_tcp", "sidecar", "generic"] {
                            ui.selectable_value(&mut self.adopt_kind, kind.to_string(), kind);
                        }
                    });
                field(ui, "Label", &mut self.adopt_label, "optional");
                if ui.button("Adopt").clicked() {
                    if let Ok(port) = self.adopt_port.trim().parse::<u16>() {
                        let dev = registry::adopt(
                            &self.adopt_host.clone(),
                            port,
                            &self.adopt_kind.clone(),
                            &self.adopt_label.clone(),
                        );
                        self.registry.devices.push(dev);
                        registry::save(&self.registry);
                        self.note("target adopted");
                    } else {
                        self.note("adopt: port must be 1-65535");
                    }
                }
            });
        });
        ui.separator();
        card_frame(ui, |ui| {
            ui.strong("Bridge quick-send");
            field(ui, "Title", &mut self.bridge_title, "event title");
            field(ui, "Summary", &mut self.bridge_summary, "optional");
            ui.horizontal(|ui| {
                if ui.button(self.tr("ui.apphub.send_aiwatcher")).clicked() {
                    self.spawn_bridge_event(self.bridge_title.clone(), self.bridge_summary.clone());
                }
            });
            field(ui, "Speak", &mut self.speak_text, "max 1000 chars");
            if ui.button(self.tr("ui.apphub.speak_mcp")).clicked() {
                self.spawn_speak(self.speak_text.clone());
            }
            field(ui, "Webhook URL", &mut self.bridge_url, "http(s) only");
            if ui.button(self.tr("ui.apphub.post_webhook")).clicked() {
                let url = self.bridge_url.clone();
                let title = if self.bridge_title.trim().is_empty() {
                    "sdrcraft-mcp".to_string()
                } else {
                    self.bridge_title.clone()
                };
                let summary = self.bridge_summary.clone();
                self.spawn(move || async move {
                    Job::Bridge(
                        dispatch(Command::BridgeWebhook {
                            url,
                            title,
                            summary: if summary.trim().is_empty() {
                                None
                            } else {
                                Some(summary)
                            },
                        })
                        .await,
                    )
                });
            }
        });
    }

    pub(super) fn page_chat(&mut self, ui: &mut egui::Ui) {
        ui.heading(self.tr("ui.page.ai_command"));
        if self.llm_model.trim().is_empty() {
            // Explicit no model selected guard (craft-floor + SETTINGS_LLM rule 6).
            ui.colored_label(RED, self.tr("ui.chat.no_model"));
        }
        ui.small(format!(
            "Chat via {} / {} (key in OS vault, never on disk).",
            self.llm_provider, self.llm_model
        ));
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                if self.chat_log.is_empty() {
                    ui.small("Try: list devices, tune 101.5 mhz, spectrum, gnuradio health...");
                }
                for (role, text) in &self.chat_log {
                    ui.horizontal(|ui| {
                        ui.strong(format!("{role}:"));
                        ui.label(text);
                    });
                }
            });
        ui.horizontal(|ui| {
            let input = ui.text_edit_singleline(&mut self.chat_input);
            if ui.button("Send").clicked()
                && !self.chat_input.trim().is_empty()
                && !self.llm_model.trim().is_empty()
            {
                let prompt = self.chat_input.clone();
                self.chat_log.push(("you".to_string(), prompt.clone()));
                self.chat_input.clear();
                self.spawn_chat(prompt);
            }
            if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let prompt = self.chat_input.clone();
                if !prompt.trim().is_empty() && !self.llm_model.trim().is_empty() {
                    self.chat_log.push(("you".to_string(), prompt.clone()));
                    self.chat_input.clear();
                    self.spawn_chat(prompt);
                }
            }
        });
        if ui.button(self.tr("ui.chat.clear")).clicked() {
            self.chat_log.clear();
        }
    }

    pub(super) fn page_help(&mut self, ui: &mut egui::Ui) {
        ui.heading(self.tr("ui.help.primer_heading"));
        ui.small("Horizontal tabs, like the legacy Help page.");
        let tabs = [
            "Tune and listen",
            "Spectrum",
            "Stations",
            "Mock and Demo",
            "Buying a dongle",
            "Antennas",
            "Police and TV",
            "Morse and text",
            "HackRF and TX safety",
        ];
        ui.horizontal_wrapped(|ui| {
            for (idx, tab) in tabs.iter().enumerate() {
                if ui.selectable_label(self.help_tab == idx, *tab).clicked() {
                    self.help_tab = idx;
                }
            }
        });
        ui.separator();
        match self.help_tab {
            0 => {
                card_frame(ui, |ui| {
                    ui.heading(self.tr("ui.help.tuning_bands"));
                    ui.label("Enter a frequency in MHz on the Spectrum page (0.5-1766) and press Tune, or pick a band card on Listen.");
                    ui.label("Under 24 MHz (HF / MW / LW): 0.5-24 MHz needs an RTL-SDR Blog v4 (direct sampling) or a native HF radio like the SDRplay RSP1B (1 kHz-2 GHz, 14-bit). A plain R820T2 stick (including Nooelec NESDR Nano 2 Plus) starts near 24-25 MHz.");
                    ui.label("Interesting signals under 24 MHz: DCF77 (77.5 kHz) and WWV/CHU time stations, European LW/MW at night, shortwave broadcast bands (49m/41m/31m/25m/19m), 40m/20m amateur HF (7.074 / 14.074 MHz FT8, 14.0956 MHz WSPR), Shanwick/Gander HF aero & VOLMET, DDH47 weatherfax, and 27 MHz CB.");
                    ui.label("With a Ham It Up upconverter, add 125 MHz and use AM: BBC 198 kHz is 125.198 MHz.");
                    ui.small("Full details: docs/TUNING_RANGE.md");
                });
            }
            1 => {
                card_frame(ui, |ui| {
                    ui.heading(self.tr("ui.help.spectrum_waterfall"));
                    ui.label("Refresh spectrum runs a 2048-pt Hamming-windowed rustfft FFT in dB. The peak readout shows the strongest frequency bin.");
                    ui.label("Waterfall accumulates the last 60 rows (newest at the bottom). WebSocket streaming broadcasts live JSON frames on demand.");
                });
            }
            2 => {
                card_frame(ui, |ui| {
                    ui.heading(self.tr("ui.help.stations_online"));
                    ui.label("11 seeded stations across LW, MW, SW, VHF, and UHF work completely offline with program schedules.");
                    ui.label("Online search queries radio-browser.info (25,000+ internet streams). Signal ID Wiki explains modes like FT8, RTTY, and APRS.");
                });
            }
            3 => {
                card_frame(ui, |ui| {
                    ui.heading(self.tr("ui.help.demo_mode"));
                    ui.label("When no RTL-SDR stick or rtl_tcp server is connected, SDRCraft automatically runs in Demo Mode using deterministic synthetic IQ (four demo tones + drift).");
                    ui.label("Spectrum, Waterfall, Scan, Presets, and Play Demo FM (cpal audio) all work out of the box without hardware. Use the top-bar Demo Mode / Try Hardware button to switch.");
                });
            }
            4 => {
                card_frame(ui, |ui| {
                    ui.heading(self.tr("ui.help.hardware_guide"));
                    ui.label("Cheap RTL2832U + R820T2 TV-tuner sticks (8-bit, ~2.4 MHz BW, e.g. Nooelec NESDR Nano 2 Plus) cover ~25-1750 MHz. They work for FM, airband, and 1090 MHz ADS-B, but overload near strong local stations.");
                    ui.label("SDRplay RSP1B (recommended): 1 kHz-2 GHz, 14-bit, automatic preselection, MW/FM and DAB notches, 4.7 V Bias-T. Hear it in SDRconnect. This window does not open it. Procedure: docs/RSP1B.md.");
                    ui.label("Airspy HF+ Discovery: benchmark HF sensitivity (9 kHz-31 MHz, 60-260 MHz, open drivers), but no UHF.");
                    ui.label("RTL-SDR Blog v4: best budget stick (0.5-1766 MHz HF direct sampling), still 8-bit dynamic range.");
                    ui.label("HackRF One: 1 MHz-6 GHz 8-bit transceiver with high noise floor; skip for RX-only listening.");
                    ui.label("Windows RTL-SDR setup: install WinUSB via Zadig, then serve the stick with rtl_tcp on port 1234.");
                });
            }
            5 => {
                ui.label("The whip in the box hears a few strong local FM stations and sometimes nearby aircraft. It is a poor size for shortwave, it sits in the laptop's noise, and a vertical rod mismatches many horizontal FM broadcasts. Extend it, and move the stick to a window on a USB extension, before you decide the dongle is deaf.");
                ui.label("A dipole kit (two telescopic rods) is the indoor upgrade. Each side is about a quarter wave: 75 cm near 100 MHz, about 7 cm near 1090 MHz. An outdoor vertical or a discone is the VHF/UHF step (airband, repeaters, 1090 MHz).");
                ui.label("Wire between trees is the shortwave antenna. A dipole is two equal wires fed in the middle, about 150 / f(MHz) metres end to end. An inverted-V is that dipole with the centre high and the ends low. One long wire to a tree works too if it has a counterpoise.");
                ui.label("A Yagi is a boom of parallel rods that hears best from the front. A log-periodic looks similar and covers a wider band. A rhombic is four long wires in a diamond (a rhombus), tens of metres on a side, aimed at one horizon. A small loop is the indoor HF answer when you cannot hang wire. One antenna will not be good at 7 MHz and at 1090 MHz.");
                ui.small("Full note: docs/ANTENNAS.md. This build only receives.");
            }
            6 => {
                ui.heading(self.tr("ui.help.police_chatter"));
                ui.label("It is mostly not a thing anymore, and where the voice is still in the clear the law is local. In the Hollywood era, police, fire, and ambulances used ordinary analog FM. A scanner could follow a pursuit. Many US fire and EMS channels are still like that, and some smaller police departments still are. Large US cities have moved to digital trunking (P25), and a growing share of police channels are encrypted, so a whip hears hiss or nothing. Europe went further: police voice in Austria, Germany, and most of the EU is TETRA, and it is encrypted. You will not hear units being dispatched.");
                ui.label("Listening to encrypted police radio, or trying to remove that encryption, is unlawful. This program has no decoder for TETRA or for encrypted P25, and it will not grow one. Broadcast FM, shortwave broadcasts, and amateur radio are the listens that stay both audible and ordinary. Airband is technically open AM; some countries still treat it as a private communication. Check before you leave it running.");
                ui.heading(self.tr("ui.help.terrestrial_tv"));
                ui.label("Analog television is off the air in Europe and in the United States. What is left is digital: DVB-T or DVB-T2 in Europe, ATSC in North America. A channel is about 6 to 8 MHz wide. This stick stably samples about 2.4 MHz, so it can show you a raised hump in the UHF TV band and cannot assemble a picture. The chip began life as a TV tuner. The WinUSB driver that makes it a software radio replaces the TV driver. Free-to-air television wants that TV mode, or a separate tuner. Pay TV is encrypted on top of the broadcast. This app does not remove that either.");
                ui.small("Notes: docs/POLICE_AND_TV.md.");
            }
            7 => {
                ui.heading(self.tr("ui.help.morse_rtty"));
                ui.label("Morse and RTTY are decoded from a practice tape on the Listen page. The same functions will read the air when the stick's audio is in the window. That path is not here yet, so the report says the copy is not live. PSK31, FT8, and JS8 are still for fldigi and WSJT-X. Most of that traffic is below 24 MHz. A Blog v4 can tune there. A plain R820T2 stick cannot.");
                ui.heading(self.tr("ui.help.tokyo_1seg"));
                ui.label("A garakei TV antenna is for 1seg, the mobile slice of Japanese digital terrestrial TV. Tokyo's ISDB-T stations are still on the air from Skytree. Analog TV ended in 2011. In 2026 the stations dropped the 1seg news-and-weather data pages. The program picture continues, including TOKYO MX. One segment is narrow enough that a software radio could capture it. This app has no ISDB-T demodulator, so it will not show the picture. The phone itself still can, in the Tokyo coverage area, if its tuner still works.");
                ui.heading("Walkie-talkies");
                ui.label("License-free handhelds in Austria are PMR446, around 446 MHz. The analog ones are plain FM and only carry a short distance, so you hear a worksite or a family if they are nearby. That is a private conversation, not a broadcast. Digital handhelds are not intelligible. This app does not scan them.");
                ui.heading(self.tr("ui.help.austria_mesh"));
                ui.label("Three different webs get called this. APRS on 144.800 MHz is the open amateur beacon net: positions and short text, published on purpose. MeshCom is the OeVSV LoRa mesh on 70 cm, also unencrypted and identified by callsign, bridged to APRS. Meshtastic on 868 MHz is the license-free cousin. Its default public channel is readable by every node on that preset. Private channels, and MeshCore, are actually encrypted. This app does not break those. It tunes 144.800 so you can see the bursts. The APRS line in the decoder report is a practice frame, not a station on the air.");
                ui.small("Note: docs/MORSE_TEXT_AND_HANDHELDS.md.");
            }
            _ => {
                ui.small("HackRF notes in the legacy repo are a buying guide only. This binary is RX-only by construction: no transmit command exists in the Command bus.");
            }
        }
    }

    pub(super) fn page_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Configuration");
        ui.small("LLM provider, SDR targets, and vault state.");
        card_frame(ui, |ui| {
            ui.strong("LLM Provider");
            ui.small("Chat backend for AI Command. Keys live in the OS Credential Manager, never on disk.");
            ui.horizontal(|ui| {
                ui.label("Provider");
                egui::ComboBox::from_id_salt("llm_provider")
                    .selected_text(&self.llm_provider)
                    .show_ui(ui, |ui| {
                        for p in ["ollama", "lmstudio", "openai", "anthropic", "custom"] {
                            ui.selectable_value(&mut self.llm_provider, p.to_string(), p);
                        }
                    });
            });
            field(
                ui,
                "Base URL",
                &mut self.llm_base,
                "blank = provider default",
            );
            ui.horizontal(|ui| {
                field(ui, "Model", &mut self.llm_model, "e.g. gemma4:12b");
                if ui.button(self.tr("ui.settings.elicit_models")).clicked() {
                    self.spawn_chat_models();
                }
            });
            if !self.llm_models.is_empty() {
                ui.horizontal(|ui| {
                    ui.label("Pick");
                    egui::ComboBox::from_id_salt("llm_model_pick")
                        .selected_text(&self.llm_model)
                        .show_ui(ui, |ui| {
                            for m in self.llm_models.clone() {
                                ui.selectable_value(&mut self.llm_model, m.clone(), m);
                            }
                        });
                });
            }
            ui.horizontal(|ui| {
                ui.label(self.tr("ui.settings.api_key"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.llm_key_input)
                        .password(true)
                        .hint_text("stored in OS vault"),
                );
                if ui.button(self.tr("ui.settings.save_key")).clicked() {
                    let secret = self.llm_key_input.clone();
                    self.llm_key_input.clear();
                    self.spawn_vault_save(secret);
                }
            });
            status_pill(
                ui,
                &format!("LLM: {}", self.llm_status),
                self.llm_status == "connected",
                self.llm_status == "not tested",
            );
            if ui.button(self.tr("ui.settings.test_conn")).clicked() {
                self.spawn_chat_models();
            }
            if ui.button(self.tr("ui.settings.save_settings")).clicked() {
                self.save_fields();
                self.note("settings saved to ui.json");
            }
        });
        ui.separator();
        card_frame(ui, |ui| {
            ui.strong("SDR targets (read-only import)");
            let cfg = sdrcraft_core::import::LegacyConfig::resolve();
            ui.small(format!("rtl_tcp: {}:{}", cfg.rtl_host, cfg.rtl_port));
            ui.small(format!("sidecar: {}", cfg.gnuradio_url));
            ui.small(format!("mock: {}", cfg.mock.as_str()));
            ui.small("Change via SDR_MCP_MOCK / RTL_TCP_* / GNURADIO_DEMOD_URL env, then relaunch. Adopt hosts on the App Hub page.");
        });
    }

    pub(super) fn page_logs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Logs");
            if ui.button(self.tr("ui.logs.clear_all")).clicked() {
                self.log.clear();
            }
        });
        field(ui, "Search", &mut self.logs_filter, "filter lines");
        let filter = self.logs_filter.to_ascii_lowercase();
        let lines: Vec<String> = self
            .log
            .iter()
            .filter(|l| filter.is_empty() || l.to_ascii_lowercase().contains(&filter))
            .cloned()
            .collect();
        if lines.is_empty() {
            ui.small(self.tr("ui.logs.empty"));
        }
        egui::ScrollArea::vertical()
            .max_height(400.0)
            .show(ui, |ui| {
                for line in &lines {
                    let low = line.to_ascii_lowercase();
                    if low.contains("error") || low.contains("fail") {
                        ui.colored_label(RED, egui::RichText::new(line).monospace());
                    } else {
                        ui.monospace(line);
                    }
                }
            });
    }

    pub(super) fn page_raw(&mut self, ui: &mut egui::Ui) {
        ui.heading(self.tr("ui.page.raw_json"));
        ui.small("Latest payload returned by sdrcraft-core (fleet chrome page).");
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.monospace(&self.raw);
        });
    }
}
