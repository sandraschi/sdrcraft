//! Unified RF Panadapter: VFO frequency display, live S-Meter, interactive FFT
//! spectrum with peak-hold / passband bracket / band-plan flags, and a
//! GPU-textured waterfall with scientific colormaps.

use super::theme::{ACCENT, AMBER, EMERALD, RED, SKY, SLATE, VIOLET};
use eframe::egui;
use std::collections::VecDeque;

/// Maximum rows retained in the waterfall ring buffer.
pub(super) const WATERFALL_MAX_ROWS: usize = 200;

/// Scientific waterfall colormaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WaterfallColormap {
    Turbo,
    Viridis,
    Inferno,
    SdrClassic,
}

impl WaterfallColormap {
    pub(super) const ALL: &'static [Self] =
        &[Self::Turbo, Self::Viridis, Self::Inferno, Self::SdrClassic];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Turbo => "Turbo",
            Self::Viridis => "Viridis",
            Self::Inferno => "Inferno",
            Self::SdrClassic => "SDR Classic",
        }
    }

    pub(super) fn color(self, t: f32) -> egui::Color32 {
        let stops: &[(f32, [u8; 3])] = match self {
            Self::Turbo => &[
                (0.00, [18, 22, 58]),
                (0.25, [34, 138, 230]),
                (0.50, [46, 214, 152]),
                (0.75, [245, 198, 48]),
                (1.00, [224, 46, 36]),
            ],
            Self::Viridis => &[
                (0.00, [34, 12, 66]),
                (0.25, [59, 82, 139]),
                (0.50, [33, 145, 140]),
                (0.75, [94, 201, 98]),
                (1.00, [253, 231, 37]),
            ],
            Self::Inferno => &[
                (0.00, [10, 6, 22]),
                (0.25, [87, 16, 110]),
                (0.50, [188, 55, 84]),
                (0.75, [249, 142, 9]),
                (1.00, [252, 255, 164]),
            ],
            Self::SdrClassic => &[
                (0.00, [6, 10, 26]),
                (0.30, [16, 48, 128]),
                (0.55, [22, 176, 216]),
                (0.80, [245, 210, 56]),
                (1.00, [252, 72, 62]),
            ],
        };
        sample_lut(stops, t.clamp(0.0, 1.0))
    }
}

fn sample_lut(stops: &[(f32, [u8; 3])], t: f32) -> egui::Color32 {
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = if (t1 - t0).abs() < f32::EPSILON {
                0.0
            } else {
                ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
            };
            let lerp = |a: u8, b: u8| -> u8 {
                (f32::from(a) + (f32::from(b) - f32::from(a)) * f).round() as u8
            };
            return egui::Color32::from_rgb(
                lerp(c0[0], c1[0]),
                lerp(c0[1], c1[1]),
                lerp(c0[2], c1[2]),
            );
        }
    }
    let last = stops.last().map(|(_, c)| *c).unwrap_or([255, 255, 255]);
    egui::Color32::from_rgb(last[0], last[1], last[2])
}

/// Known RF band markers drawn along the panadapter frequency axis.
pub(super) struct BandSpan {
    pub(super) name: &'static str,
    pub(super) start_mhz: f64,
    pub(super) end_mhz: f64,
    pub(super) color: egui::Color32,
}

pub(super) const BAND_PLAN: &[BandSpan] = &[
    BandSpan {
        name: "LW",
        start_mhz: 0.148,
        end_mhz: 0.284,
        color: SLATE,
    },
    BandSpan {
        name: "MW AM",
        start_mhz: 0.530,
        end_mhz: 1.710,
        color: AMBER,
    },
    BandSpan {
        name: "40m Ham",
        start_mhz: 7.000,
        end_mhz: 7.200,
        color: EMERALD,
    },
    BandSpan {
        name: "20m Ham",
        start_mhz: 14.000,
        end_mhz: 14.350,
        color: EMERALD,
    },
    BandSpan {
        name: "FM Broadcast",
        start_mhz: 87.500,
        end_mhz: 108.000,
        color: SKY,
    },
    BandSpan {
        name: "Airband AM",
        start_mhz: 118.000,
        end_mhz: 137.000,
        color: AMBER,
    },
    BandSpan {
        name: "2m Ham",
        start_mhz: 144.000,
        end_mhz: 146.000,
        color: EMERALD,
    },
    BandSpan {
        name: "70cm Ham",
        start_mhz: 430.000,
        end_mhz: 440.000,
        color: VIOLET,
    },
    BandSpan {
        name: "PMR446",
        start_mhz: 446.000,
        end_mhz: 446.200,
        color: ACCENT,
    },
    BandSpan {
        name: "ADS-B",
        start_mhz: 1089.500,
        end_mhz: 1090.500,
        color: RED,
    },
];

/// Update decaying peak-hold envelope from the latest spectrum frame.
pub(super) fn update_peak_hold(peak_hold: &mut Vec<f64>, power: &[f64]) {
    if peak_hold.len() != power.len() {
        *peak_hold = power.to_vec();
        return;
    }
    for (p, &v) in peak_hold.iter_mut().zip(power.iter()) {
        // Gentle 0.4 dB decay per sweep so transient bursts stay visible.
        *p = (*p - 0.4).max(v);
    }
}

/// Strongest value in the `step` bins from `i`. Drawing every n-th bin instead
/// dropped any carrier narrower than the step.
pub(super) fn bin_peak(power: &[f64], i: usize, step: usize) -> f64 {
    let end = (i + step.max(1)).min(power.len());
    power
        .get(i..end)
        .unwrap_or_default()
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Estimate noise floor as the median dBFS of the current spectrum.
pub(super) fn estimate_noise_floor(power: &[f64]) -> f64 {
    if power.is_empty() {
        return -90.0;
    }
    let mut sorted: Vec<f64> = power.iter().copied().filter(|v| v.is_finite()).collect();
    if sorted.is_empty() {
        return -90.0;
    }
    sorted.sort_by(|a, b| a.total_cmp(b));
    sorted[sorted.len() / 2]
}

/// Convert a dBFS reading (roughly -110..0 dBFS) to a classic S-unit label.
pub(super) fn dbfs_to_s_unit(dbfs: f64) -> String {
    // Map -93 dBFS ~= S1, +6 dB per S-unit -> -45 dBFS ~= S9.
    let s_raw = ((dbfs + 99.0) / 6.0).floor() as i32;
    if s_raw <= 1 {
        "S1".to_string()
    } else if s_raw <= 9 {
        format!("S{s_raw}")
    } else {
        let over = ((dbfs + 45.0).round() as i32).clamp(1, 60);
        format!("S9+{over}")
    }
}

/// Classic segmented VFO readout (`0098.000.000 MHz`).
/// Hover any digit and scroll wheel (or left-click +1 / right-click -1) to tune that decade.
pub(super) fn draw_vfo_readout(
    ui: &mut egui::Ui,
    tune_mhz: f64,
    min_mhz: f64,
    max_mhz: f64,
) -> Option<f64> {
    let mut new_mhz: Option<f64> = None;
    let hz_total = (tune_mhz * 1_000_000.0).round().max(0.0) as u64;
    // 10 digits: 0000.000.000 Hz (up to 9999.999999 MHz)
    let digits_str = format!("{hz_total:010}");
    let digit_bytes = digits_str.as_bytes();
    let powers: [f64; 10] = [
        1000.0, 100.0, 10.0, 1.0, 0.1, 0.01, 0.001, 0.0001, 0.00001, 0.000001,
    ];

    egui::Frame::NONE
        .fill(egui::Color32::from_rgb(7, 11, 20))
        .corner_radius(egui::CornerRadius::same(8))
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(30, 58, 92)))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                let mut leading_zero = true;
                for (i, &b) in digit_bytes.iter().enumerate() {
                    if i == 4 || i == 7 {
                        ui.label(egui::RichText::new(".").monospace().size(22.0).color(SLATE));
                    }
                    let ch = b as char;
                    if ch != '0' || i >= 3 {
                        leading_zero = false;
                    }
                    let color = if leading_zero {
                        egui::Color32::from_rgb(51, 65, 85)
                    } else if i < 4 {
                        ACCENT
                    } else if i < 7 {
                        SKY
                    } else {
                        egui::Color32::from_rgb(148, 197, 255)
                    };
                    let resp = ui.add(
                        egui::Label::new(
                            egui::RichText::new(ch.to_string())
                                .monospace()
                                .strong()
                                .size(22.0)
                                .color(color),
                        )
                        .sense(egui::Sense::click()),
                    );
                    if resp.hovered() {
                        ui.painter().rect_filled(
                            resp.rect.expand(1.0),
                            3.0,
                            egui::Color32::from_rgba_unmultiplied(34, 211, 238, 35),
                        );
                        let scroll = ui.input(|inp| inp.smooth_scroll_delta.y);
                        if scroll.abs() > 0.1 {
                            let dir = if scroll > 0.0 { 1.0 } else { -1.0 };
                            new_mhz = Some((tune_mhz + dir * powers[i]).clamp(min_mhz, max_mhz));
                        }
                    }
                    if resp.clicked() {
                        new_mhz = Some((tune_mhz + powers[i]).clamp(min_mhz, max_mhz));
                    } else if resp.secondary_clicked() {
                        new_mhz = Some((tune_mhz - powers[i]).clamp(min_mhz, max_mhz));
                    }
                }
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("MHz")
                        .monospace()
                        .size(13.0)
                        .color(SLATE),
                );
            });
        });

    new_mhz
}

/// Live S-Meter bar (`S1..S9+40`) + numeric dBFS + SNR.
pub(super) fn draw_s_meter(ui: &mut egui::Ui, peak_db: f64, noise_floor_db: f64) {
    let snr = (peak_db - noise_floor_db).max(0.0);
    let s_label = dbfs_to_s_unit(peak_db);
    let frac = ((peak_db + 100.0) / 85.0).clamp(0.0, 1.0) as f32;

    egui::Frame::NONE
        .fill(egui::Color32::from_rgb(7, 11, 20))
        .corner_radius(egui::CornerRadius::same(8))
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(30, 41, 59)))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&s_label)
                            .monospace()
                            .strong()
                            .size(14.0)
                            .color(if frac > 0.72 { AMBER } else { EMERALD }),
                    );
                    ui.label(
                        egui::RichText::new(format!("{peak_db:.1} dBFS"))
                            .monospace()
                            .size(11.0)
                            .color(SLATE),
                    );
                    ui.label(
                        egui::RichText::new(format!("SNR +{snr:.1} dB"))
                            .monospace()
                            .size(11.0)
                            .color(SKY),
                    );
                });
                let desired = egui::vec2(190.0, 10.0);
                let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
                let p = ui.painter_at(rect);
                p.rect_filled(rect, 3.0, egui::Color32::from_rgb(15, 23, 42));
                let segments = 20usize;
                let seg_w = (rect.width() - (segments as f32 - 1.0) * 1.5) / segments as f32;
                let lit = (frac * segments as f32).round() as usize;
                for idx in 0..segments {
                    let x = rect.left() + idx as f32 * (seg_w + 1.5);
                    let r = egui::Rect::from_min_size(
                        egui::pos2(x, rect.top() + 1.0),
                        egui::vec2(seg_w.max(2.0), rect.height() - 2.0),
                    );
                    let color = if idx < lit {
                        if idx < 11 {
                            EMERALD
                        } else if idx < 16 {
                            AMBER
                        } else {
                            RED
                        }
                    } else {
                        egui::Color32::from_rgb(30, 41, 59)
                    };
                    p.rect_filled(r, 1.5, color);
                }
                ui.add_space(1.0);
                let (scale_rect, _) =
                    ui.allocate_exact_size(egui::vec2(190.0, 10.0), egui::Sense::hover());
                let sp = ui.painter_at(scale_rect);
                for (frac_x, tick) in [
                    (0.0, "S1"),
                    (0.22, "S5"),
                    (0.52, "S9"),
                    (0.76, "+20"),
                    (1.0, "+40"),
                ] {
                    let tx = scale_rect.left() + frac_x * scale_rect.width();
                    let align = if frac_x <= 0.01 {
                        egui::Align2::LEFT_CENTER
                    } else if frac_x >= 0.99 {
                        egui::Align2::RIGHT_CENTER
                    } else {
                        egui::Align2::CENTER_CENTER
                    };
                    sp.text(
                        egui::pos2(tx, scale_rect.center().y),
                        align,
                        tick,
                        egui::FontId::monospace(8.5),
                        if frac_x > 0.6 { AMBER } else { SLATE },
                    );
                }
            });
        });
}

/// Live Audio VU Meter bar (RMS + peak hold indicator) alongside the S-Meter.
pub(super) fn draw_vu_meter(ui: &mut egui::Ui, rms: f32, peak: f32, muted: bool) {
    let rms_c = if muted { 0.0 } else { rms.clamp(0.0, 1.0) };
    let peak_c = if muted { 0.0 } else { peak.clamp(0.0, 1.0) };
    let db = if rms_c <= 1e-4 {
        -60.0
    } else {
        (20.0 * rms_c.log10()).clamp(-60.0, 0.0)
    };

    egui::Frame::NONE
        .fill(egui::Color32::from_rgb(7, 11, 20))
        .corner_radius(egui::CornerRadius::same(8))
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(30, 41, 59)))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(if muted { "MUTED" } else { "AF VU" })
                            .monospace()
                            .strong()
                            .size(12.0)
                            .color(if muted { RED } else { SKY }),
                    );
                    ui.label(
                        egui::RichText::new(format!("{db:+.0} dB"))
                            .monospace()
                            .size(11.0)
                            .color(SLATE),
                    );
                });
                let desired = egui::vec2(120.0, 10.0);
                let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
                let p = ui.painter_at(rect);
                p.rect_filled(rect, 3.0, egui::Color32::from_rgb(15, 23, 42));
                let fill_w = rect.width() * rms_c;
                if fill_w > 1.0 {
                    let color = if rms_c > 0.85 {
                        RED
                    } else if rms_c > 0.65 {
                        AMBER
                    } else {
                        EMERALD
                    };
                    let r = egui::Rect::from_min_size(
                        egui::pos2(rect.left(), rect.top() + 1.0),
                        egui::vec2(fill_w, rect.height() - 2.0),
                    );
                    p.rect_filled(r, 2.0, color);
                }
                if peak_c > 0.02 {
                    let px = rect.left() + rect.width() * peak_c;
                    p.line_segment(
                        [egui::pos2(px, rect.top()), egui::pos2(px, rect.bottom())],
                        egui::Stroke::new(1.5, egui::Color32::WHITE),
                    );
                }
            });
        });
}

/// Upload/refresh the GPU-backed waterfall texture from the ring buffer.
pub(super) fn sync_waterfall_texture(
    ctx: &egui::Context,
    texture: &mut Option<egui::TextureHandle>,
    rows: &VecDeque<Vec<f32>>,
    colormap: WaterfallColormap,
    min_db: f32,
    max_db: f32,
) {
    let h = rows.len().max(1);
    let w = rows.back().map(Vec::len).unwrap_or(256).max(1);
    let span = (max_db - min_db).max(5.0);
    let mut pixels = vec![colormap.color(0.0); w * h];
    for (row_idx, row) in rows.iter().enumerate() {
        // Newest row at the top (row 0) so waterfall scrolls downward like SDR++/GQRX.
        let y = h.saturating_sub(1).saturating_sub(row_idx);
        let base = y * w;
        for (x, &v) in row.iter().take(w).enumerate() {
            let t = ((v - min_db) / span).clamp(0.0, 1.0);
            pixels[base + x] = colormap.color(t);
        }
    }
    let img = egui::ColorImage::new([w, h], pixels);
    match texture {
        Some(handle) => handle.set(img, egui::TextureOptions::LINEAR),
        None => {
            *texture =
                Some(ctx.load_texture("sdrcraft_waterfall_tex", img, egui::TextureOptions::LINEAR));
        }
    }
}

/// Interactive unified Panadapter (Spectrum top + GPU-textured Waterfall bottom).
/// Returns `Some(new_mhz)` when the user clicks or scrolls to retune.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_panadapter(
    ui: &mut egui::Ui,
    freqs: &[f64],
    power: &[f64],
    peak_hold: &[f64],
    show_peak_hold: bool,
    show_band_plan: bool,
    tune_mhz: f64,
    vfo_offset_hz: f64,
    passband_khz: f64,
    tune_step_khz: f64,
    min_mhz: f64,
    max_mhz: f64,
    wf_min_db: f32,
    wf_max_db: f32,
    wf_texture: Option<&egui::TextureHandle>,
    wf_rows_len: usize,
    colormap: WaterfallColormap,
    span_zoom: f64,
    bookmarks: &[sdrcraft_core::bookmarks::Bookmark],
) -> Option<f64> {
    let mut retune: Option<f64> = None;
    let width = ui.available_width().max(320.0);
    let spec_h = 225.0;
    let wf_h = 235.0;
    let zoom = span_zoom.clamp(1.0, 8.0);
    let full_span_mhz = if freqs.len() >= 2 {
        ((freqs[freqs.len() - 1] - freqs[0]).abs() / 1_000_000.0).max(0.05)
    } else {
        2.048
    };
    let span_mhz = (full_span_mhz / zoom).max(0.01);
    let start_mhz = tune_mhz - span_mhz * 0.5;
    let end_mhz = tune_mhz + span_mhz * 0.5;
    let u_half = (0.5 / zoom) as f32;
    let u0 = (0.5 - u_half).clamp(0.0, 0.49);
    let u1 = (0.5 + u_half).clamp(0.51, 1.0);

    // --- 1. Spectrum pane ---
    let (spec_rect, spec_resp) =
        ui.allocate_exact_size(egui::vec2(width, spec_h), egui::Sense::click_and_drag());
    let p = ui.painter_at(spec_rect);
    p.rect_filled(spec_rect, 6.0, egui::Color32::from_rgb(6, 10, 18));
    p.rect_stroke(
        spec_rect,
        6.0,
        egui::Stroke::new(1.0, egui::Color32::from_rgb(30, 41, 59)),
        egui::StrokeKind::Inside,
    );

    let pad_l = 44.0;
    let pad_r = 10.0;
    let pad_t = 22.0;
    let pad_b = 20.0;
    let plot = egui::Rect::from_min_max(
        egui::pos2(spec_rect.left() + pad_l, spec_rect.top() + pad_t),
        egui::pos2(spec_rect.right() - pad_r, spec_rect.bottom() - pad_b),
    );

    let lo = f64::from(wf_min_db);
    let hi = f64::from(wf_max_db).max(lo + 10.0);
    let db_span = hi - lo;
    let y_of = |db: f64| -> f32 {
        let norm = ((db - lo) / db_span).clamp(0.0, 1.0) as f32;
        plot.bottom() - norm * plot.height()
    };
    let x_of_mhz = |mhz: f64| -> f32 {
        let norm = ((mhz - start_mhz) / span_mhz).clamp(0.0, 1.0) as f32;
        plot.left() + norm * plot.width()
    };

    // dB grid lines
    let grid_stroke = egui::Stroke::new(
        0.6,
        egui::Color32::from_rgba_unmultiplied(148, 163, 184, 34),
    );
    for step in 0..=4 {
        let frac = step as f32 / 4.0;
        let y = plot.top() + frac * plot.height();
        let db = hi - f64::from(frac) * db_span;
        p.line_segment(
            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            grid_stroke,
        );
        p.text(
            egui::pos2(plot.left() - 4.0, y),
            egui::Align2::RIGHT_CENTER,
            format!("{db:.0}"),
            egui::FontId::monospace(9.5),
            SLATE,
        );
    }

    // Frequency grid lines + bottom labels
    for step in 0..=4 {
        let frac = step as f32 / 4.0;
        let x = plot.left() + frac * plot.width();
        let mhz = start_mhz + f64::from(frac) * span_mhz;
        p.line_segment(
            [egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())],
            grid_stroke,
        );
        p.text(
            egui::pos2(x, plot.bottom() + 9.0),
            egui::Align2::CENTER_CENTER,
            format!("{mhz:.3}"),
            egui::FontId::monospace(9.5),
            SLATE,
        );
    }

    // Band-plan ribbons along top margin
    if show_band_plan {
        for band in BAND_PLAN {
            if band.end_mhz >= start_mhz && band.start_mhz <= end_mhz {
                let x0 = x_of_mhz(band.start_mhz.max(start_mhz));
                let x1 = x_of_mhz(band.end_mhz.min(end_mhz));
                let ribbon = egui::Rect::from_min_max(
                    egui::pos2(x0, spec_rect.top() + 3.0),
                    egui::pos2(x1.max(x0 + 3.0), spec_rect.top() + 17.0),
                );
                let fill = egui::Color32::from_rgba_unmultiplied(
                    band.color.r(),
                    band.color.g(),
                    band.color.b(),
                    40,
                );
                p.rect_filled(ribbon, 3.0, fill);
                if ribbon.width() > 38.0 {
                    p.text(
                        ribbon.center(),
                        egui::Align2::CENTER_CENTER,
                        band.name,
                        egui::FontId::proportional(9.5),
                        band.color,
                    );
                }
            }
        }
    }

    // Visual passband filter bracket around active software VFO frequency
    let vfo_mhz = tune_mhz + vfo_offset_hz / 1_000_000.0;
    let half_pb_mhz = (passband_khz / 2000.0).max(span_mhz * 0.004);
    let pb_l = x_of_mhz(vfo_mhz - half_pb_mhz);
    let pb_r = x_of_mhz(vfo_mhz + half_pb_mhz);
    let pb_rect = egui::Rect::from_min_max(
        egui::pos2(pb_l, plot.top()),
        egui::pos2(pb_r.max(pb_l + 2.0), plot.bottom()),
    );
    p.rect_filled(
        pb_rect,
        0.0,
        egui::Color32::from_rgba_unmultiplied(34, 211, 238, 28),
    );
    let center_x = x_of_mhz(vfo_mhz);
    p.line_segment(
        [
            egui::pos2(center_x, plot.top()),
            egui::pos2(center_x, plot.bottom()),
        ],
        egui::Stroke::new(1.2, RED),
    );

    // User bookmark flags on the frequency axis
    for bm in bookmarks {
        if bm.freq_mhz >= start_mhz && bm.freq_mhz <= end_mhz {
            let bx = x_of_mhz(bm.freq_mhz);
            p.line_segment(
                [egui::pos2(bx, plot.top()), egui::pos2(bx, plot.bottom())],
                egui::Stroke::new(
                    0.9,
                    egui::Color32::from_rgba_unmultiplied(251, 191, 36, 140),
                ),
            );
            p.text(
                egui::pos2(bx + 3.0, plot.top() + 10.0),
                egui::Align2::LEFT_CENTER,
                &bm.name,
                egui::FontId::proportional(9.5),
                AMBER,
            );
        }
    }

    // Spectrum trace + peak hold + noise floor
    if power.len() >= 2 {
        let n = power.len();
        let i_start = ((u0 * (n - 1) as f32).floor() as usize).min(n - 2);
        let i_end = ((u1 * (n - 1) as f32).ceil() as usize).clamp(i_start + 1, n - 1);
        let vis_n = i_end - i_start + 1;
        let step = (vis_n / 512).max(1);
        let mut pts = Vec::with_capacity(vis_n / step + 2);
        for i in (i_start..=i_end).step_by(step) {
            let frac = (i - i_start) as f32 / (i_end - i_start) as f32;
            let x = plot.left() + frac * plot.width();
            pts.push(egui::pos2(x, y_of(bin_peak(power, i, step))));
        }
        // Two-tier vertical gradient fill under spectrum trace
        for seg in pts.windows(2) {
            let avg_y = (seg[0].y + seg[1].y) * 0.5;
            let mid_y = (avg_y + plot.bottom()) * 0.5;
            let w = seg[1].x.max(seg[0].x + 1.0);
            p.rect_filled(
                egui::Rect::from_min_max(egui::pos2(seg[0].x, avg_y), egui::pos2(w, mid_y)),
                0.0,
                egui::Color32::from_rgba_unmultiplied(34, 211, 238, 46),
            );
            p.rect_filled(
                egui::Rect::from_min_max(egui::pos2(seg[0].x, mid_y), egui::pos2(w, plot.bottom())),
                0.0,
                egui::Color32::from_rgba_unmultiplied(14, 116, 144, 22),
            );
        }
        // Soft bloom halo + crisp primary trace
        p.add(egui::Shape::line(
            pts.clone(),
            egui::Stroke::new(4.2, egui::Color32::from_rgba_unmultiplied(34, 211, 238, 42)),
        ));
        p.add(egui::Shape::line(pts, egui::Stroke::new(1.5, ACCENT)));

        // Noise floor line
        let nf = estimate_noise_floor(&power[i_start..=i_end]);
        let nf_y = y_of(nf);
        p.line_segment(
            [
                egui::pos2(plot.left(), nf_y),
                egui::pos2(plot.right(), nf_y),
            ],
            egui::Stroke::new(0.8, egui::Color32::from_rgba_unmultiplied(52, 211, 153, 90)),
        );

        // Peak hold trace
        if show_peak_hold && peak_hold.len() == n {
            let mut ph_pts = Vec::with_capacity(vis_n / step + 2);
            for i in (i_start..=i_end).step_by(step) {
                let frac = (i - i_start) as f32 / (i_end - i_start) as f32;
                let x = plot.left() + frac * plot.width();
                ph_pts.push(egui::pos2(x, y_of(bin_peak(peak_hold, i, step))));
            }
            p.add(egui::Shape::line(
                ph_pts,
                egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgba_unmultiplied(251, 191, 36, 175),
                ),
            ));
        }
    } else {
        p.text(
            plot.center(),
            egui::Align2::CENTER_CENTER,
            "No spectrum yet - click Refresh or Start Live Sweep",
            egui::FontId::monospace(11.5),
            SLATE,
        );
    }

    // Hover crosshair + click-to-tune + wheel-to-tune on spectrum
    if let Some(pos) = spec_resp.hover_pos() {
        if plot.contains(pos) {
            let frac = ((pos.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
            let hover_mhz = start_mhz + f64::from(frac) * span_mhz;
            let offset_khz = (hover_mhz - tune_mhz) * 1000.0;
            let hover_db = if !power.is_empty() {
                let idx = ((frac * (power.len() - 1) as f32).round() as usize).min(power.len() - 1);
                power[idx]
            } else {
                lo
            };
            p.line_segment(
                [
                    egui::pos2(pos.x, plot.top()),
                    egui::pos2(pos.x, plot.bottom()),
                ],
                egui::Stroke::new(
                    0.8,
                    egui::Color32::from_rgba_unmultiplied(248, 250, 252, 120),
                ),
            );
            let label = format!("{hover_mhz:.4} MHz ({offset_khz:+.1} kHz)  {hover_db:.1} dBFS");
            p.text(
                egui::pos2(plot.right() - 4.0, plot.top() + 10.0),
                egui::Align2::RIGHT_CENTER,
                label,
                egui::FontId::monospace(10.0),
                egui::Color32::from_rgb(226, 232, 240),
            );
            let scroll = ui.input(|inp| inp.smooth_scroll_delta.y);
            if scroll.abs() > 0.1 {
                let dir = if scroll > 0.0 { 1.0 } else { -1.0 };
                retune = Some((tune_mhz + dir * (tune_step_khz / 1000.0)).clamp(min_mhz, max_mhz));
            }
        }
    }
    if spec_resp.clicked() {
        if let Some(pos) = spec_resp.interact_pointer_pos() {
            if plot.contains(pos) {
                let frac = ((pos.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
                let clicked_mhz = (start_mhz + f64::from(frac) * span_mhz).clamp(min_mhz, max_mhz);
                retune = Some(clicked_mhz);
            }
        }
    }

    ui.add_space(3.0);

    // --- 2. Synchronized GPU-Textured Waterfall pane ---
    let (wf_rect, wf_resp) = ui.allocate_exact_size(egui::vec2(width, wf_h), egui::Sense::click());
    let wp = ui.painter_at(wf_rect);
    wp.rect_filled(wf_rect, 6.0, egui::Color32::from_rgb(4, 7, 14));
    let wf_plot = egui::Rect::from_min_max(
        egui::pos2(wf_rect.left() + pad_l, wf_rect.top() + 4.0),
        egui::pos2(wf_rect.right() - pad_r, wf_rect.bottom() - 4.0),
    );
    if let (Some(tex), true) = (wf_texture, wf_rows_len > 0) {
        let uv = egui::Rect::from_min_max(egui::pos2(u0, 0.0), egui::pos2(u1, 1.0));
        wp.image(tex.id(), wf_plot, uv, egui::Color32::WHITE);
    } else {
        wp.text(
            wf_plot.center(),
            egui::Align2::CENTER_CENTER,
            "Waterfall idle - click Refresh or Start Live Sweep",
            egui::FontId::monospace(11.5),
            SLATE,
        );
    }
    // Vertical dB colormap legend bar in the left waterfall gutter
    let bar_x0 = wf_rect.left() + 8.0;
    let bar_x1 = wf_rect.left() + 18.0;
    let bar_top = wf_plot.top() + 10.0;
    let bar_bot = wf_plot.bottom() - 10.0;
    let bar_steps = 32usize;
    let seg_h = (bar_bot - bar_top) / bar_steps as f32;
    for s in 0..bar_steps {
        let t = 1.0 - (s as f32 / (bar_steps - 1) as f32);
        let y0 = bar_top + s as f32 * seg_h;
        wp.rect_filled(
            egui::Rect::from_min_max(egui::pos2(bar_x0, y0), egui::pos2(bar_x1, y0 + seg_h + 0.5)),
            0.0,
            colormap.color(t),
        );
    }
    wp.text(
        egui::pos2(bar_x1 + 3.0, bar_top + 4.0),
        egui::Align2::LEFT_CENTER,
        format!("{wf_max_db:.0}"),
        egui::FontId::monospace(8.5),
        SLATE,
    );
    wp.text(
        egui::pos2(bar_x1 + 3.0, bar_bot - 4.0),
        egui::Align2::LEFT_CENTER,
        format!("{wf_min_db:.0}"),
        egui::FontId::monospace(8.5),
        SLATE,
    );
    // Active VFO carrier line across waterfall
    let wf_vfo_frac = ((vfo_mhz - start_mhz) / span_mhz).clamp(0.0, 1.0) as f32;
    let wf_center = wf_plot.left() + wf_plot.width() * wf_vfo_frac;
    wp.line_segment(
        [
            egui::pos2(wf_center, wf_plot.top()),
            egui::pos2(wf_center, wf_plot.bottom()),
        ],
        egui::Stroke::new(
            1.0,
            egui::Color32::from_rgba_unmultiplied(248, 113, 113, 130),
        ),
    );
    wp.rect_stroke(
        wf_rect,
        6.0,
        egui::Stroke::new(1.0, egui::Color32::from_rgb(30, 41, 59)),
        egui::StrokeKind::Inside,
    );
    if wf_resp.clicked() {
        if let Some(pos) = wf_resp.interact_pointer_pos() {
            if wf_plot.contains(pos) {
                let frac = ((pos.x - wf_plot.left()) / wf_plot.width()).clamp(0.0, 1.0);
                let clicked_mhz = (start_mhz + f64::from(frac) * span_mhz).clamp(min_mhz, max_mhz);
                retune = Some(clicked_mhz);
            }
        }
    }

    retune
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colormaps_cover_unit_interval() {
        for map in WaterfallColormap::ALL {
            let c0 = map.color(-0.5);
            let c5 = map.color(0.5);
            let c1 = map.color(1.5);
            assert_ne!(c0, c1, "colormap {:?} should vary", map);
            assert_ne!(c0, c5, "colormap {:?} midpoint should differ", map);
        }
    }

    #[test]
    fn s_unit_scales_monotonically() {
        assert_eq!(dbfs_to_s_unit(-105.0), "S1");
        assert_eq!(dbfs_to_s_unit(-45.0), "S9");
        assert_eq!(dbfs_to_s_unit(-25.0), "S9+20");
    }

    #[test]
    fn peak_hold_tracks_and_decays() {
        let mut ph = Vec::new();
        update_peak_hold(&mut ph, &[-80.0, -40.0]);
        assert_eq!(ph, vec![-80.0, -40.0]);
        update_peak_hold(&mut ph, &[-80.0, -70.0]);
        assert!((ph[1] - (-40.4)).abs() < 1e-6);
    }

    #[test]
    fn noise_floor_is_median() {
        assert!((estimate_noise_floor(&[-90.0, -85.0, -20.0]) - (-85.0)).abs() < 1e-6);
        // A one-bin carrier between two drawn points stays visible.
        let mut power = vec![-70.0; 16];
        power[5] = -10.0;
        assert_eq!(bin_peak(&power, 4, 4), -10.0);
        assert_eq!(bin_peak(&power, 8, 4), -70.0);
        assert_eq!(bin_peak(&power, 14, 4), -70.0);
    }
}
