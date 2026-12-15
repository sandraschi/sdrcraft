//! Top menu bar and modal overlays (Command Palette, Shortcuts, Licenses, About).

use super::*;

impl SdrApp {
    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Status").clicked() {
                    self.page = Page::Status;
                    self.spawn_status();
                    ui.close();
                }
                if ui.button("Quit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    ui.close();
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui.button("Settings").clicked() {
                    self.page = Page::Settings;
                    ui.close();
                }
            });
            ui.menu_button("View", |ui| {
                if ui.button("Dark").clicked() {
                    self.dark_mode = true;
                    ui.close();
                }
                if ui.button("Light").clicked() {
                    self.dark_mode = false;
                    ui.close();
                }
                if ui.button("English").clicked() {
                    self.lang_de = false;
                    ui.close();
                }
                if ui.button("Deutsch").clicked() {
                    self.lang_de = true;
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
                if ui.button("Stations").clicked() {
                    self.page = Page::Stations;
                    ui.close();
                }
            });
            ui.menu_button("Modify", |ui| {
                if ui.button("Tools").clicked() {
                    self.page = Page::Tools;
                    ui.close();
                }
            });
            ui.menu_button("Commands", |ui| {
                if ui.button("Command Palette").clicked() {
                    self.overlay = Overlay::Palette;
                    ui.close();
                }
                if ui.button("Refresh status").clicked() {
                    self.spawn_status();
                    ui.close();
                }
            });
            ui.menu_button("Window", |ui| {
                if ui.button("Chat").clicked() {
                    self.page = Page::Chat;
                    ui.close();
                }
                if ui.button("Logs").clicked() {
                    self.page = Page::Logs;
                    ui.close();
                }
                if ui.button("Raw JSON").clicked() {
                    self.page = Page::Raw;
                    ui.close();
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("SDR Primer / Help").clicked() {
                    self.page = Page::Help;
                    ui.close();
                }
                ui.separator();
                if ui.button("Command Palette").clicked() {
                    self.overlay = Overlay::Palette;
                    ui.close();
                }
                if ui.button("Keyboard Shortcuts").clicked() {
                    self.overlay = Overlay::Shortcuts;
                    ui.close();
                }
                if ui.button("Licenses").clicked() {
                    self.overlay = Overlay::Licenses;
                    ui.close();
                }
                if ui.button("About").clicked() {
                    self.overlay = Overlay::About;
                    ui.close();
                }
            });
        });
    }

    pub(super) fn draw_overlay(&mut self, ctx: &egui::Context) {
        if self.overlay == Overlay::None {
            return;
        }
        let which = self.overlay;
        let title = match which {
            Overlay::Palette => "Command Palette",
            Overlay::Shortcuts => "Keyboard Shortcuts",
            Overlay::Licenses => "Licenses",
            Overlay::About => "About",
            Overlay::None => return,
        };
        let mut open = true;
        egui::Window::new(title).open(&mut open).show(ctx, |ui| {
            match which {
                Overlay::Palette => {
                    for page in Page::all() {
                        if ui.button(page.label()).clicked() {
                            self.page = *page;
                            self.overlay = Overlay::None;
                        }
                    }
                }
                Overlay::Shortcuts => {
                    ui.label("Ctrl+wheel zooms the window. Click the percent to reset.");
                }
                Overlay::Licenses => {
                    ui.label("SDRCraft is MIT OR Apache-2.0. See LICENSE-MIT and LICENSE-APACHE.");
                }
                Overlay::About => {
                    ui.label("SDRCraft receives with an RTL-SDR stick or mock data. This build does not transmit. A licensed amateur uses a separate radio. Explorers carry a registered 406 MHz locator beacon. See docs/TRANSMIT_BOXES_AND_BEACONS.md.");
                }
                Overlay::None => {}
            }
        });
        if !open {
            self.overlay = Overlay::None;
        }
    }
}
