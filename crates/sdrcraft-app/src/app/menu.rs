//! Craft-standard top menu bar, hotkeys, and modal overlays
//! (Command Palette, Keyboard Shortcuts, Help Center, Licenses, About).

use super::help_center::{self, HelpCenterTab};
use super::*;

struct ShortcutRow {
    group: &'static str,
    keys: &'static str,
    action: &'static str,
}

const SHORTCUTS: &[ShortcutRow] = &[
    ShortcutRow {
        group: "General",
        keys: "Ctrl+Shift+P",
        action: "Open Command Palette",
    },
    ShortcutRow {
        group: "General",
        keys: "F1",
        action: "Open Keyboard Shortcuts",
    },
    ShortcutRow {
        group: "General",
        keys: "Ctrl+,",
        action: "Open Settings / Preferences",
    },
    ShortcutRow {
        group: "General",
        keys: "Ctrl+J",
        action: "Open AI Chat",
    },
    ShortcutRow {
        group: "General",
        keys: "Ctrl+Q",
        action: "Quit SDRCraft",
    },
    ShortcutRow {
        group: "View",
        keys: "Ctrl+B",
        action: "Toggle Navigation Sidebar",
    },
    ShortcutRow {
        group: "View",
        keys: "Ctrl+Wheel",
        action: "Zoom UI scale in / out",
    },
    ShortcutRow {
        group: "View",
        keys: "Click % pill",
        action: "Reset UI zoom to 100%",
    },
];

impl SdrApp {
    pub(super) fn handle_global_hotkeys(&mut self, ctx: &egui::Context) {
        let (palette, shortcuts, toggle_sidebar, chat, prefs, quit) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            let shift = i.modifiers.shift;
            (
                cmd && shift && i.key_pressed(egui::Key::P),
                i.key_pressed(egui::Key::F1),
                cmd && !shift && i.key_pressed(egui::Key::B),
                cmd && !shift && i.key_pressed(egui::Key::J),
                cmd && !shift && i.key_pressed(egui::Key::Comma),
                cmd && !shift && i.key_pressed(egui::Key::Q),
            )
        });
        if palette {
            self.overlay = Overlay::Palette;
        } else if shortcuts {
            self.overlay = Overlay::Shortcuts;
        } else if toggle_sidebar {
            self.show_sidebar = !self.show_sidebar;
        } else if chat {
            self.page = Page::Chat;
        } else if prefs {
            self.page = Page::Settings;
        } else if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button(self.tr("ui.action.refresh_status")).clicked() {
                    self.page = Page::Status;
                    self.spawn_status();
                    ui.close();
                }
                if ui.button("Settings / Preferences...  (Ctrl+,)").clicked() {
                    self.page = Page::Settings;
                    ui.close();
                }
                ui.separator();
                if ui.button(self.tr("ui.menu.quit_shortcut")).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    ui.close();
                }
            });

            ui.menu_button("Edit", |ui| {
                if ui.button(self.tr("ui.menu.copy_tuned_freq")).clicked() {
                    ui.ctx().copy_text(format!("{:.4} MHz", self.tune_mhz));
                    self.note(format!("copied {:.4} MHz", self.tune_mhz));
                    ui.close();
                }
                if ui.button(self.tr("ui.menu.copy_raw_json")).clicked() {
                    ui.ctx().copy_text(self.raw.clone());
                    self.note("copied raw JSON snapshot");
                    ui.close();
                }
                ui.separator();
                if ui.button(self.tr("ui.menu.prefs_shortcut")).clicked() {
                    self.page = Page::Settings;
                    ui.close();
                }
            });

            ui.menu_button("View", |ui| {
                let sidebar_lbl = self.tr("ui.menu.sidebar_shortcut");
                if ui.checkbox(&mut self.show_sidebar, sidebar_lbl).changed() {
                    ui.close();
                }
                ui.separator();
                ui.menu_button(self.tr("ui.menu.interface_theme"), |ui| {
                    for skin in AppSkin::ALL {
                        if ui
                            .selectable_label(self.skin == *skin, skin.label())
                            .clicked()
                        {
                            self.skin = *skin;
                            ui.close();
                        }
                    }
                });
                ui.menu_button("Language", |ui| {
                    if ui.selectable_label(!self.lang_de, "English").clicked() {
                        self.lang_de = false;
                        ui.close();
                    }
                    if ui.selectable_label(self.lang_de, "Deutsch").clicked() {
                        self.lang_de = true;
                        ui.close();
                    }
                });
                ui.separator();
                if ui.button("Listen").clicked() {
                    self.page = Page::Overview;
                    ui.close();
                }
                if ui.button("Spectrum").clicked() {
                    self.page = Page::Spectrum;
                    ui.close();
                }
                if ui.button("Waterfall").clicked() {
                    self.page = Page::Waterfall;
                    ui.close();
                }
            });

            ui.menu_button("Insert", |ui| {
                if ui.button(self.tr("ui.tuner.scan_devices")).clicked() {
                    self.spawn_devices();
                    ui.close();
                }
                if ui.button(self.tr("ui.tuner.use_demo_mode")).clicked() {
                    self.spawn_mock(Some(true));
                    self.spawn_devices();
                    self.spawn_spectrum();
                    ui.close();
                }
                if ui.button(self.tr("ui.tuner.try_hardware")).clicked() {
                    self.spawn_mock(Some(false));
                    self.spawn_devices();
                    self.spawn_spectrum();
                    ui.close();
                }
                if ui.button(self.tr("ui.tuner.use_rsp1b_full")).clicked() {
                    self.spawn_front("rsp1b");
                    ui.close();
                }
                ui.separator();
                if ui.button(self.tr("ui.tuner.stations_presets")).clicked() {
                    self.page = Page::Stations;
                    ui.close();
                }
            });

            ui.menu_button("Modify", |ui| {
                let audio_text = if self.audio_running {
                    "Stop Audio Relay"
                } else {
                    "Start Audio Relay"
                };
                if ui.button(audio_text).clicked() {
                    self.spawn_audio_toggle();
                    ui.close();
                }
                let sweep_lbl = self.tr("ui.demod.live_sweep");
                if ui.checkbox(&mut self.live_sweep, sweep_lbl).changed() {
                    ui.close();
                }
                ui.separator();
                if ui.button(self.tr("ui.demod.tools_decoders")).clicked() {
                    self.page = Page::Tools;
                    ui.close();
                }
            });

            ui.menu_button("Commands", |ui| {
                if ui.button(self.tr("ui.menu.palette_shortcut")).clicked() {
                    self.overlay = Overlay::Palette;
                    ui.close();
                }
                if ui.button(self.tr("ui.action.refresh_status")).clicked() {
                    self.spawn_status();
                    ui.close();
                }
                if ui.button("Copy Practice Tapes (Morse/RTTY/APRS)").clicked() {
                    self.spawn_decode();
                    ui.close();
                }
            });

            ui.menu_button("Window", |ui| {
                if ui.button(self.tr("ui.window.reset_layout")).clicked() {
                    self.show_sidebar = true;
                    ui.ctx().set_zoom_factor(1.0);
                    self.zoom_saved = 1.0;
                    ui.close();
                }
                ui.separator();
                for page in Page::all() {
                    if ui
                        .selectable_label(self.page == *page, page.label())
                        .clicked()
                    {
                        self.page = *page;
                        ui.close();
                    }
                }
            });

            ui.menu_button("Help", |ui| {
                if ui.button(self.tr("ui.menu.palette_shortcut")).clicked() {
                    self.overlay = Overlay::Palette;
                    ui.close();
                }
                if ui.button(self.tr("ui.menu.shortcuts_shortcut")).clicked() {
                    self.overlay = Overlay::Shortcuts;
                    ui.close();
                }
                if ui.button("User Guide...").clicked() {
                    let url = sdrcraft_user_guide_url();
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    ui.close();
                }
                ui.separator();
                if ui.button("Getting Started...").clicked() {
                    self.open_help_center(HelpCenterTab::GetStarted);
                    ui.close();
                }
                if ui.button("Usage (GUI, CLI & MCP)...").clicked() {
                    self.open_help_center(HelpCenterTab::Usage);
                    ui.close();
                }
                if ui.button("Tips & Tricks...").clicked() {
                    self.open_help_center(HelpCenterTab::Tips);
                    ui.close();
                }
                if ui.button("Common Pitfalls & Safety...").clicked() {
                    self.open_help_center(HelpCenterTab::Pitfalls);
                    ui.close();
                }
                if ui.button("Planned Extensions...").clicked() {
                    self.open_help_center(HelpCenterTab::Planned);
                    ui.close();
                }
                if ui.button(self.tr("ui.help.bundled_skills")).clicked() {
                    self.open_help_center(HelpCenterTab::BundledSkills);
                    ui.close();
                }
                if ui.button("Project Files & Docs...").clicked() {
                    self.open_help_center(HelpCenterTab::ProjectDocs);
                    ui.close();
                }
                ui.separator();
                if ui.button("Licenses & Notices...").clicked() {
                    self.overlay = Overlay::Licenses;
                    ui.close();
                }
                if ui.button(self.tr("ui.menu.about_sdrcraft")).clicked() {
                    self.overlay = Overlay::About;
                    ui.close();
                }
            });
        });
    }

    pub(super) fn open_help_center(&mut self, tab: HelpCenterTab) {
        self.help_center_tab = tab;
        self.overlay = Overlay::HelpCenter;
    }

    pub(super) fn draw_overlay(&mut self, ctx: &egui::Context) {
        if self.overlay == Overlay::None {
            return;
        }
        let which = self.overlay;
        let title = match which {
            Overlay::Palette => "Command Palette",
            Overlay::Shortcuts => "Keyboard Shortcuts",
            Overlay::HelpCenter => "SDRCraft Help Center",
            Overlay::Licenses => "Licenses & Notices",
            Overlay::About => "About SDRCraft",
            Overlay::None => return,
        };
        let default_size = match which {
            Overlay::HelpCenter => egui::vec2(760.0, 520.0),
            Overlay::Palette | Overlay::Shortcuts => egui::vec2(460.0, 380.0),
            Overlay::Licenses | Overlay::About => egui::vec2(480.0, 260.0),
            Overlay::None => egui::vec2(400.0, 300.0),
        };
        let mut open = true;
        egui::Window::new(title)
            .open(&mut open)
            .default_size(default_size)
            .resizable(true)
            .show(ctx, |ui| match which {
                Overlay::Palette => {
                    ui.horizontal(|ui| {
                        ui.label("Filter:");
                        ui.text_edit_singleline(&mut self.palette_filter);
                    });
                    ui.separator();
                    let q = self.palette_filter.trim().to_ascii_lowercase();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for page in Page::all() {
                            let label = page.label();
                            if (q.is_empty() || label.to_ascii_lowercase().contains(&q))
                                && ui.button(format!("Page: {label}")).clicked()
                            {
                                self.page = *page;
                                self.overlay = Overlay::None;
                            }
                        }
                        if (q.is_empty() || "refresh status".contains(&q))
                            && ui.button(self.tr("ui.palette.refresh_status")).clicked()
                        {
                            self.spawn_status();
                            self.overlay = Overlay::None;
                        }
                        if (q.is_empty() || "toggle audio".contains(&q))
                            && ui.button(self.tr("ui.palette.toggle_audio")).clicked()
                        {
                            self.spawn_audio_toggle();
                            self.overlay = Overlay::None;
                        }
                        if (q.is_empty() || "help center".contains(&q))
                            && ui.button(self.tr("ui.palette.open_help")).clicked()
                        {
                            self.open_help_center(HelpCenterTab::GetStarted);
                        }
                    });
                }
                Overlay::Shortcuts => {
                    ui.horizontal(|ui| {
                        ui.label("Filter:");
                        ui.text_edit_singleline(&mut self.shortcuts_filter);
                    });
                    ui.separator();
                    let q = self.shortcuts_filter.trim().to_ascii_lowercase();
                    egui::Grid::new("shortcuts_grid")
                        .striped(true)
                        .num_columns(3)
                        .show(ui, |ui| {
                            ui.strong("Group");
                            ui.strong("Shortcut");
                            ui.strong("Action");
                            ui.end_row();
                            for row in SHORTCUTS {
                                if q.is_empty()
                                    || row.group.to_ascii_lowercase().contains(&q)
                                    || row.keys.to_ascii_lowercase().contains(&q)
                                    || row.action.to_ascii_lowercase().contains(&q)
                                {
                                    ui.label(row.group);
                                    ui.monospace(row.keys);
                                    ui.label(row.action);
                                    ui.end_row();
                                }
                            }
                        });
                }
                Overlay::HelpCenter => {
                    help_center::draw_help_center_body(
                        ui,
                        &mut self.help_center_tab,
                        &mut self.help_doc_idx,
                    );
                }
                Overlay::Licenses => {
                    ui.heading(self.tr("ui.dialog.legal_heading"));
                    ui.add_space(6.0);
                    ui.label("License: Dual-licensed under MIT OR Apache-2.0. See LICENSE-MIT, LICENSE-APACHE, NOTICE, and ATTRIBUTION.md.");
                    ui.add_space(4.0);
                    ui.label("Safety: Compiled with #![forbid(unsafe_code)] and zero-panic clippy lints (unwrap_used, expect_used, panic, todo, unimplemented denied).");
                    ui.add_space(4.0);
                    ui.label("RF Policy: Receive-only by construction. No transmit command or TX path exists in this binary.");
                }
                Overlay::About => {
                    ui.heading(format!("SDRCraft v{}", env!("CARGO_PKG_VERSION")));
                    ui.add_space(6.0);
                    ui.label("Pure-Rust receive-only desktop radio workstation (ArtCraft 3-tier: sdrcraft-core, sdrcraft-mcp, sdrcraft-app).");
                    ui.add_space(4.0);
                    ui.label("100% Safe Rust (#![forbid(unsafe_code)]). Receives via rtl_tcp, sdrcraft-rsp (SDRplay RSP1B), or Demo Mode.");
                    ui.add_space(4.0);
                    ui.label("This build does not transmit. Explorers carry a registered 406 MHz locator beacon (docs/TRANSMIT_BOXES_AND_BEACONS.md).");
                }
                Overlay::None => {}
            });
        if !open {
            self.overlay = Overlay::None;
        }
    }
}

fn sdrcraft_user_guide_url() -> String {
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent();
        for _ in 0..4 {
            if let Some(d) = dir {
                let candidate = d.join("docs").join("guide").join("index.md");
                if candidate.is_file() {
                    let normalized = candidate.to_string_lossy().replace('\\', "/");
                    return format!("file:///{normalized}");
                }
                dir = d.parent();
            } else {
                break;
            }
        }
    }
    "https://github.com/sandraschi/sdrcraft/blob/main/docs/guide/index.md".to_string()
}
