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
        if !self.onboarding_dismissed {
            card_frame(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Welcome to SDRCraft");
                    ui.small("Receive-only RF workstation. Starts in Demo Mode with zero hardware required.");
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(self.tr("ui.onboarding.open_panadapter"))
                        .clicked()
                    {
                        self.page = Page::Spectrum;
                        self.live_sweep = true;
                        self.spawn_spectrum();
                    }
                    if ui.button(self.tr("ui.onboarding.open_help")).clicked() {
                        self.open_help_center(help_center::HelpCenterTab::GetStarted);
                    }
                    if ui.small_button(self.tr("ui.onboarding.dismiss")).clicked() {
                        self.onboarding_dismissed = true;
                    }
                });
            });
            ui.add_space(6.0);
        }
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
}
