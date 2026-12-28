//! Visual theme tokens, dark/light visuals, and reusable chrome widgets.

use eframe::egui;

// ---------------------------------------------------------------------------
// Theme + chrome (fleet shell)
// ---------------------------------------------------------------------------

pub(super) const ACCENT: egui::Color32 = egui::Color32::from_rgb(34, 211, 238);
pub(super) const SKY: egui::Color32 = egui::Color32::from_rgb(56, 189, 248);
pub(super) const EMERALD: egui::Color32 = egui::Color32::from_rgb(52, 211, 153);
pub(super) const AMBER: egui::Color32 = egui::Color32::from_rgb(251, 191, 36);
pub(super) const RED: egui::Color32 = egui::Color32::from_rgb(248, 113, 113);
pub(super) const VIOLET: egui::Color32 = egui::Color32::from_rgb(167, 139, 250);
pub(super) const SLATE: egui::Color32 = egui::Color32::from_rgb(148, 163, 184);

/// Harsh dark visuals: near-black panels, cyan accents, 12px card radius.
pub(super) fn harsh_visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(egui::Color32::from_rgb(242, 246, 252));
    visuals.window_fill = egui::Color32::from_rgb(2, 6, 18);
    visuals.panel_fill = egui::Color32::from_rgb(10, 18, 34);
    visuals.extreme_bg_color = egui::Color32::from_rgb(2, 6, 18);
    visuals.code_bg_color = egui::Color32::from_rgb(4, 10, 24);
    visuals.faint_bg_color = egui::Color32::from_rgb(16, 28, 50);
    visuals.warn_fg_color = egui::Color32::from_rgb(255, 200, 120);
    visuals.error_fg_color = egui::Color32::from_rgb(255, 130, 130);
    visuals.widgets.noninteractive.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(200, 212, 230));
    visuals.widgets.inactive.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(235, 242, 252));
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.5, egui::Color32::WHITE);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5, egui::Color32::WHITE);
    visuals.selection.bg_fill = egui::Color32::from_rgb(36, 64, 107);
    visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    visuals.hyperlink_color = egui::Color32::from_rgb(125, 180, 255);
    visuals.window_corner_radius = egui::CornerRadius::same(12);
    visuals.menu_corner_radius = egui::CornerRadius::same(8);
    visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(38, 54, 84));
    visuals.widgets.inactive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 66, 102));
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5, ACCENT);
    visuals
}

/// Light companion (slate-50 panels, white cards).
pub(super) fn crisp_light_visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::light();
    visuals.override_text_color = Some(egui::Color32::from_rgb(15, 23, 42));
    visuals.window_fill = egui::Color32::from_rgb(248, 250, 252);
    visuals.panel_fill = egui::Color32::from_rgb(248, 250, 252);
    visuals.extreme_bg_color = egui::Color32::from_rgb(241, 245, 249);
    visuals.code_bg_color = egui::Color32::from_rgb(241, 245, 249);
    visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(226, 232, 240));
    visuals.widgets.inactive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(203, 213, 225));
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5, ACCENT);
    visuals.window_corner_radius = egui::CornerRadius::same(12);
    visuals.menu_corner_radius = egui::CornerRadius::same(8);
    visuals
}

/// Selectable Craft radio workstation skins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AppSkin {
    ObsidianCyan,
    AmberRig,
    PhosphorNight,
    CrispLight,
}

impl AppSkin {
    pub(super) const ALL: &'static [Self] = &[
        Self::ObsidianCyan,
        Self::AmberRig,
        Self::PhosphorNight,
        Self::CrispLight,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::ObsidianCyan => "Obsidian Cyan (Dark)",
            Self::AmberRig => "Amber Rig (Vintage Dark)",
            Self::PhosphorNight => "Phosphor Night (Green)",
            Self::CrispLight => "Crisp Light",
        }
    }

    pub(super) fn is_dark(self) -> bool {
        !matches!(self, Self::CrispLight)
    }

    pub(super) fn as_id(self) -> &'static str {
        match self {
            Self::ObsidianCyan => "obsidian_cyan",
            Self::AmberRig => "amber_rig",
            Self::PhosphorNight => "phosphor_night",
            Self::CrispLight => "crisp_light",
        }
    }

    pub(super) fn from_id(id: &str) -> Option<Self> {
        match id.trim() {
            "obsidian_cyan" => Some(Self::ObsidianCyan),
            "amber_rig" => Some(Self::AmberRig),
            "phosphor_night" => Some(Self::PhosphorNight),
            "crisp_light" => Some(Self::CrispLight),
            _ => None,
        }
    }
}

pub(super) fn apply_skin(ctx: &egui::Context, skin: AppSkin) {
    let dark = skin.is_dark();
    let theme = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    let visuals = match skin {
        AppSkin::ObsidianCyan => harsh_visuals(),
        AppSkin::AmberRig => {
            let mut v = harsh_visuals();
            v.panel_fill = egui::Color32::from_rgb(16, 12, 8);
            v.window_fill = egui::Color32::from_rgb(24, 18, 12);
            v.extreme_bg_color = egui::Color32::from_rgb(10, 8, 5);
            v.selection.bg_fill = egui::Color32::from_rgb(120, 72, 16);
            v.selection.stroke = egui::Stroke::new(1.0, AMBER);
            v.hyperlink_color = AMBER;
            v
        }
        AppSkin::PhosphorNight => {
            let mut v = harsh_visuals();
            v.panel_fill = egui::Color32::from_rgb(6, 14, 10);
            v.window_fill = egui::Color32::from_rgb(10, 22, 15);
            v.extreme_bg_color = egui::Color32::from_rgb(4, 9, 6);
            v.selection.bg_fill = egui::Color32::from_rgb(16, 88, 56);
            v.selection.stroke = egui::Stroke::new(1.0, EMERALD);
            v.hyperlink_color = EMERALD;
            v
        }
        AppSkin::CrispLight => crisp_light_visuals(),
    };
    ctx.set_visuals(visuals);
    let mut style = (*ctx.style_of(theme)).clone();
    {
        use egui::TextStyle::*;
        for (text_style, size) in [
            (Body, 16.0),
            (Button, 16.0),
            (Heading, 23.0),
            (Monospace, 14.0),
            (Small, 13.0),
        ] {
            if let Some(font) = style.text_styles.get_mut(&text_style) {
                font.size = size;
            }
        }
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
    }
    ctx.set_style_of(theme, style);
}

/// Ctrl+MouseWheel global zoom via egui's own zoom delta (the sanctioned
/// path). Read the delta inside `input`, mutate `ctx` outside - never nest
/// `ctx` reads inside the `input` closure (RwLock re-entrancy deadlock).
pub(super) fn handle_zoom(ctx: &egui::Context) {
    let zoom = ctx.input(|input| input.zoom_delta());
    if (zoom - 1.0).abs() > f32::EPSILON {
        ctx.set_zoom_factor((ctx.zoom_factor() * zoom).clamp(0.6, 2.5));
    }
}

/// Theme toggle: vector sun / crescent moon (glyphs would be tofu).
pub(super) fn theme_toggle_button(ui: &mut egui::Ui, dark_mode: &mut bool) {
    let size = egui::vec2(30.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if resp.clicked() {
        *dark_mode = !*dark_mode;
    }
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&resp);
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(6),
            visuals.bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let center = rect.center();
        if *dark_mode {
            // Sun: disc + 8 rays.
            ui.painter().circle_filled(center, 6.0, AMBER);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::PI / 4.0;
                let (dx, dy) = (a.cos(), a.sin());
                ui.painter().line_segment(
                    [
                        center + egui::vec2(dx * 8.0, dy * 8.0),
                        center + egui::vec2(dx * 11.0, dy * 11.0),
                    ],
                    egui::Stroke::new(1.5, AMBER),
                );
            }
        } else {
            // Crescent: slate disc with panel-colored bite.
            ui.painter().circle_filled(center, 7.0, SLATE);
            ui.painter()
                .circle_filled(center + egui::vec2(3.0, -2.0), 6.0, visuals.bg_fill);
        }
    }
    resp.on_hover_text("Toggle dark / light theme");
}

/// Card container matching the legacy `Card` look (border + radius).
pub(super) fn card_frame(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::group(ui.style())
        .corner_radius(egui::CornerRadius::same(12))
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 66, 102)))
        .show(ui, add_contents);
}

/// One band on the Listen page. Returns true when its button is pressed.
pub(super) fn listen_card(
    ui: &mut egui::Ui,
    title: &str,
    range: &str,
    blurb: &str,
    action: &str,
    color: egui::Color32,
) -> bool {
    let mut go = false;
    egui::Frame::group(ui.style())
        .corner_radius(egui::CornerRadius::same(12))
        .stroke(egui::Stroke::new(1.0, color))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(210.0);
            ui.set_max_width(250.0);
            ui.colored_label(color, egui::RichText::new(title).strong());
            ui.small(range);
            ui.label(blurb);
            if ui.button(action).clicked() {
                go = true;
            }
        });
    go
}

/// Hero KPI: small label over a big colored value.
pub(super) fn hero_kpi(ui: &mut egui::Ui, label: &str, value: &str, color: egui::Color32) {
    ui.vertical(|ui| {
        ui.small(label);
        ui.colored_label(color, egui::RichText::new(value).size(22.0).strong());
    });
}

/// Status pill: painted dot + label (dots are geometry, never glyphs).
pub(super) fn status_pill(ui: &mut egui::Ui, label: &str, good: bool, warn: bool) {
    ui.horizontal(|ui| {
        let color = if good {
            EMERALD
        } else if warn {
            AMBER
        } else {
            SLATE
        };
        let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 4.0, color);
        ui.label(label);
    });
}

/// Labeled single-line text field.
pub(super) fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.text_edit_singleline(value).on_hover_text(hint);
    });
}

// ---------------------------------------------------------------------------
// Navigation + jobs
// ---------------------------------------------------------------------------
