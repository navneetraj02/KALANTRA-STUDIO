//! Page 07 — DaVinci-Grade Color, Scopes, Wheels & Node Graph Suite (Matches Image 5 1-to-1):
//! - Top strip with Mode Tabs & Color Space presets (`Rec.709`, `HLG`, `PQ HDR`)
//! - Upper 3-column studio: Left Video Scopes (RGB Parade + Vectorscope + Luma Waveform) |
//!   Center Live Program Monitor | Right Color Node Graph + Basic Correction / Tone / Curves
//! - Middle strip: 5 Colorful Draggable Color Wheels (`LIFT`, `SHADOWS`, `GAMMA`, `GAIN`, `OFFSET`)
//!   with Reset & live R/G/B readouts wired directly to `lumetri`
//! - Bottom: Live Timeline / Project Bin / Audio Meters dock area.

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

fn ensure_and_set_lumetri(app: &mut FilmcraftApp, param: &str, value: serde_json::Value, merge: bool) {
    let Some(clip) = super::ensure_clip_ready(app) else {
        return;
    };
    let has_lumetri = app
        .session
        .active_sequence()
        .and_then(|q| q.find_item(filmcraft_project::ClipId(clip)))
        .is_some_and(|(_, item)| item.effects.iter().any(|e| e.effect == "lumetri"));
    if !has_lumetri {
        let _ = app.session.execute("effects.apply", json!({"clips": [clip], "effect": "lumetri"}));
    }
    let _ = app.session.execute("effects.setParam", json!({"clip": clip, "effect": "lumetri", "param": param, "value": value, "merge": merge}));
}

fn read_lumetri_float(app: &FilmcraftApp, param: &str, default: f64) -> f64 {
    let clip = app.session.state.selection.first().copied().or_else(|| {
        app.session
            .active_sequence()
            .and_then(|q| q.video_tracks.iter().flat_map(|t| t.items.iter()).next().map(|i| i.id))
    });
    clip.and_then(|cid| app.session.active_sequence().and_then(|q| q.find_item(cid)))
        .and_then(|(_, it)| it.effects.iter().find(|e| e.effect == "lumetri"))
        .and_then(|eff| eff.param(param))
        .and_then(|p| match p.value {
            filmcraft_project::ParamValue::Float(v) => Some(v),
            _ => None,
        })
        .unwrap_or(default)
}

fn read_lumetri_point(app: &FilmcraftApp, param: &str) -> [f64; 2] {
    let clip = app.session.state.selection.first().copied().or_else(|| {
        app.session
            .active_sequence()
            .and_then(|q| q.video_tracks.iter().flat_map(|t| t.items.iter()).next().map(|i| i.id))
    });
    clip.and_then(|cid| app.session.active_sequence().and_then(|q| q.find_item(cid)))
        .and_then(|(_, it)| it.effects.iter().find(|e| e.effect == "lumetri"))
        .and_then(|eff| eff.param(param))
        .and_then(|p| match p.value {
            filmcraft_project::ParamValue::Vec2(v) => Some([v.x, v.y]),
            _ => None,
        })
        .unwrap_or([0.0, 0.0])
}

fn draw_hue_wheel(ui: &mut egui::Ui, title: &str, rad: f32, offset: [f64; 2]) -> (egui::Response, Pos2) {
    let (wheel_r, r) = ui.allocate_exact_size(Vec2::new(rad * 2.5, rad * 2.5 + 16.0), Sense::click_and_drag());
    let p = ui.painter();
    let center = Pos2::new(wheel_r.center().x, wheel_r.top() + rad + 6.0);
    let segs = 32usize;
    for s in 0..segs {
        let a0 = (s as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((s + 1) as f32 / segs as f32) * std::f32::consts::TAU;
        let hue = s as f32 / segs as f32;
        let r_c = ((hue * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
        let g_c = (2.0 - (hue * 6.0 - 2.0).abs()).clamp(0.0, 1.0);
        let b_c = (2.0 - (hue * 6.0 - 4.0).abs()).clamp(0.0, 1.0);
        let col = Color32::from_rgb((r_c * 235.0) as u8, (g_c * 235.0) as u8, (b_c * 235.0) as u8);
        p.line_segment([center + Vec2::new(a0.cos(), a0.sin()) * rad, center + Vec2::new(a1.cos(), a1.sin()) * rad], Stroke::new(3.6, col));
    }
    p.circle_filled(center, rad - 3.0, Color32::from_rgb(16, 19, 25));
    p.circle_stroke(center, rad - 3.0, Stroke::new(1.0, Color32::from_rgb(44, 50, 64)));
    p.line_segment([Pos2::new(center.x - rad * 0.45, center.y), Pos2::new(center.x + rad * 0.45, center.y)], Stroke::new(0.7, Color32::from_rgb(76, 84, 100)));
    p.line_segment([Pos2::new(center.x, center.y - rad * 0.45), Pos2::new(center.x, center.y + rad * 0.45)], Stroke::new(0.7, Color32::from_rgb(76, 84, 100)));
    let puck = Pos2::new(
        center.x + (offset[0] as f32).clamp(-1.0, 1.0) * (rad - 6.0),
        center.y - (offset[1] as f32).clamp(-1.0, 1.0) * (rad - 6.0),
    );
    p.line_segment([center, puck], Stroke::new(1.0, Color32::from_rgba_unmultiplied(224, 169, 72, 120)));
    p.circle_filled(puck, 3.6, pal::GOLD_BRIGHT);
    p.text(Pos2::new(wheel_r.center().x, wheel_r.top() + 1.0), egui::Align2::CENTER_TOP, title, egui::FontId::proportional(9.5), Color32::from_rgb(206, 214, 228));
    (r, center)
}

pub fn show_full(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let top_h = 40.0;
    let wheels_h = 148.0;
    let avail_after_top = (rect.height() - top_h - wheels_h).max(220.0);
    let upper_h = (avail_after_top * 0.62).clamp(180.0, 390.0);

    let top_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_h));
    let upper_rect = Rect::from_min_size(Pos2::new(rect.left(), top_rect.bottom()), Vec2::new(rect.width(), upper_h));
    let wheels_rect = Rect::from_min_size(Pos2::new(rect.left(), upper_rect.bottom()), Vec2::new(rect.width(), wheels_h));
    let bot_rect = Rect::from_min_max(Pos2::new(rect.left(), wheels_rect.bottom()), rect.max);

    // 1. Top Navigation & Mode Strip
    ui.painter().rect_filled(top_rect, CornerRadius::ZERO, pal::CHROME_BLACK);
    ui.painter().line_segment([Pos2::new(top_rect.left(), top_rect.bottom()), Pos2::new(top_rect.right(), top_rect.bottom())], Stroke::new(1.0, pal::BORDER_ROYAL));
    let mut top_ui = ui.new_child(egui::UiBuilder::new().max_rect(top_rect.shrink2(Vec2::new(10.0, 4.0))));
    top_ui.horizontal_centered(|ui| {
        ui.label(RichText::new("07 · COLOR & SCOPES").strong().size(12.5).color(pal::GOLD_BRIGHT));
        ui.separator();
        for (id, label) in [
            ("wheels", "3-Way Wheels & Primary"),
            ("curves", "Tone Curves & Parade"),
            ("hsl", "HSL Secondary"),
            ("looks", "Film Looks & LUTs"),
        ] {
            let active = app.ui.kalantra.color_wheels_tab == id;
            let btn = egui::Button::new(RichText::new(label).size(11.0).strong().color(if active { pal::OBSIDIAN_BG } else { Color32::WHITE }))
                .fill(if active { pal::GOLD } else { Color32::from_rgb(26, 30, 40) })
                .corner_radius(CornerRadius::same(4));
            if ui.add(btn).clicked() {
                app.ui.kalantra.color_wheels_tab = id.into();
            }
        }
        ui.separator();
        for (lbl, col, val) in [("Boost Sat +30", "saturation", 130.0), ("Warm +20", "temperature", 20.0), ("Vignette", "vignette_amount", -1.4)] {
            if ui.small_button(lbl).clicked() {
                ensure_and_set_lumetri(app, col, json!(val), false);
                app.ui.status = format!("Applied {lbl}");
            }
        }
        for (lbl, id) in [("Rec.709", "Rec709"), ("HLG", "Rec2020Hlg"), ("PQ HDR", "Rec2020Pq")] {
            if ui.small_button(lbl).clicked() {
                let _ = super::ensure_clip_ready(app);
                let _ = app.session.execute("sequence.setWorkingColorSpace", json!({"colorSpace": id}));
                app.ui.status = format!("Color Space set to {lbl}");
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("A/B Wipe").clicked() {
                let cur = app.ui.program.display_mode() == Some(crate::state::DisplayMode::Comparison);
                let cmd = if cur { "view.display.composite" } else { "view.display.comparison" };
                let ctx = ui.ctx().clone();
                let _ = crate::menus::invoke(app, &ctx, cmd, json!({}));
            }
            if royal_button(ui, "Lumetri Scopes").clicked() {
                app.show_panel(crate::dock::PanelKind::LumetriScopes);
            }
        });
    });

    // 2. Upper 3-Column Area: Video Scopes | Program Monitor | Color Node Graph + Sliders
    let scopes_w = (upper_rect.width() * 0.27).clamp(240.0, 380.0);
    let insp_w = (upper_rect.width() * 0.28).clamp(260.0, 400.0);
    let scopes_r = Rect::from_min_size(upper_rect.min, Vec2::new(scopes_w, upper_rect.height()));
    let prg_r = Rect::from_min_size(Pos2::new(scopes_r.right(), upper_rect.top()), Vec2::new((upper_rect.width() - scopes_w - insp_w).max(200.0), upper_rect.height()));
    let insp_r = Rect::from_min_max(Pos2::new(prg_r.right(), upper_rect.top()), upper_rect.max);

    // 2a. Left: Real Live Video Scopes (Parade / Vectorscope / Waveform via scope_worker)
    let mut sc_ui = ui.new_child(egui::UiBuilder::new().max_rect(scopes_r.shrink(4.0)));
    studio_card(&mut sc_ui, "Video Scopes · Live Engine Scopes", |ui| {
        let av = ui.available_size();
        let inner = Rect::from_min_size(ui.cursor().min, Vec2::new(av.x.max(120.0), av.y.max(130.0)));
        ui.allocate_rect(inner, Sense::hover());
        crate::panels::scopes::show(app, ui, inner);
    });

    // 2b. Center: Live Program Monitor
    crate::panels::monitor::show(app, ui, prg_r, crate::panels::monitor::Which::Program);

    // 2c. Right: Color Node Graph + Grading Sliders
    let mut in_ui = ui.new_child(egui::UiBuilder::new().max_rect(insp_r.shrink(4.0)));
    egui::ScrollArea::vertical().id_salt("kalantra.color.insp").show(&mut in_ui, |ui| {
        studio_card(ui, "Node Graph", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (lbl, tab) in [("01 Primaries", "wheels"), ("02 Curves", "curves"), ("03 HSL Qual", "hsl"), ("04 Looks", "looks")] {
                    let active = app.ui.kalantra.color_wheels_tab == tab;
                    if (if active { gold_button(ui, lbl) } else { royal_button(ui, lbl) }).clicked() {
                        app.ui.kalantra.color_wheels_tab = tab.into();
                    }
                }
            });
        });
        ui.add_space(4.0);
        studio_card(ui, "Basic Correction & Tone", |ui| {
            ui.horizontal(|ui| {
                ui.label("Temp:");
                let resp = ui.add(egui::Slider::new(&mut app.ui.kalantra.color_raw_wb, 2500.0..=9500.0).suffix(" K"));
                if resp.changed() {
                    let temp = ((app.ui.kalantra.color_raw_wb - 5600.0) / 40.0).clamp(-100.0, 100.0);
                    ensure_and_set_lumetri(app, "temperature", json!(temp), true);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Exposure:");
                let resp = ui.add(egui::Slider::new(&mut app.ui.kalantra.color_raw_exposure, -4.0..=4.0).suffix(" EV"));
                if resp.changed() {
                    ensure_and_set_lumetri(app, "exposure", json!(app.ui.kalantra.color_raw_exposure), true);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Contrast:");
                let resp = ui.add(egui::Slider::new(&mut app.ui.kalantra.color_raw_contrast, -100.0..=100.0));
                if resp.changed() {
                    ensure_and_set_lumetri(app, "contrast", json!(app.ui.kalantra.color_raw_contrast), true);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Highlights:");
                let resp = ui.add(egui::Slider::new(&mut app.ui.kalantra.color_raw_highlights, -100.0..=100.0));
                if resp.changed() {
                    ensure_and_set_lumetri(app, "highlights", json!(app.ui.kalantra.color_raw_highlights), true);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Shadows:");
                let resp = ui.add(egui::Slider::new(&mut app.ui.kalantra.color_raw_shadows, -100.0..=100.0));
                if resp.changed() {
                    ensure_and_set_lumetri(app, "shadows", json!(app.ui.kalantra.color_raw_shadows), true);
                }
            });
        });
    });

    // 3. Middle Strip: 5 Large Draggable Wheels / Curves / HSL / Film Looks
    ui.painter().rect_filled(wheels_rect, CornerRadius::ZERO, pal::PANEL_BLACK);
    ui.painter().line_segment([Pos2::new(wheels_rect.left(), wheels_rect.top()), Pos2::new(wheels_rect.right(), wheels_rect.top())], Stroke::new(1.0, pal::BORDER_ROYAL));
    ui.painter().line_segment([Pos2::new(wheels_rect.left(), wheels_rect.bottom()), Pos2::new(wheels_rect.right(), wheels_rect.bottom())], Stroke::new(1.0, pal::BORDER_ROYAL));
    let mut w_ui = ui.new_child(egui::UiBuilder::new().max_rect(wheels_rect.shrink2(Vec2::new(12.0, 6.0))));
    show_wheels_panel(app, &mut w_ui);

    // 4. Bottom Dock Area (Project Bin + Timeline + Audio Meters)
    app.dock_area(ui, bot_rect);
}

fn show_wheels_panel(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    match app.ui.kalantra.color_wheels_tab.as_str() {
        "looks" => {
            ui.horizontal_wrapped(|ui| {
                for (idx, lbl) in [
                    (0u32, "Reset Neutral"),
                    (1, "Teal & Orange"),
                    (2, "Warm Film"),
                    (3, "Cool Blue"),
                    (4, "Bleach Bypass"),
                    (5, "Faded Matte"),
                    (6, "Monochrome Noir"),
                    (7, "Golden Hour"),
                    (8, "Night Neon"),
                ] {
                    if gold_button(ui, lbl).clicked() {
                        ensure_and_set_lumetri(app, "look", json!(idx), false);
                        app.ui.status = format!("Applied Film Look: {lbl}");
                    }
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.color_look_name).hint_text("Save custom look…").desired_width(140.0));
                if royal_button(ui, "Save Look").clicked() && !app.ui.kalantra.color_look_name.trim().is_empty() {
                    let _ = app.session.execute("kalantra.color.saveLook", json!({"name": app.ui.kalantra.color_look_name, "exposure": app.ui.kalantra.color_raw_exposure}));
                    app.ui.kalantra.color_look_name.clear();
                }
                for look in app.session.project.studio.color_looks.clone().iter().rev().take(5) {
                    if ui.button(format!("★ {}", look.name)).clicked() {
                        let _ = app.session.execute("kalantra.color.applyLook", json!({"id": look.id}));
                    }
                }
            });
        }
        "hsl" => {
            ui.label(RichText::new("HSL Secondary Color Qualifier (Isolate & Shift Hue/Sat)").color(pal::ROYAL_BLUE_BRIGHT));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (lbl, hue, range, sat) in [
                    ("Skin Tones Isolate", 22.0, 28.0, 110.0),
                    ("Sky Blue Enhance", 205.0, 35.0, 130.0),
                    ("Foliage Emerald", 125.0, 40.0, 125.0),
                ] {
                    if royal_button(ui, lbl).clicked() {
                        ensure_and_set_lumetri(app, "hsl_on", json!(true), false);
                        ensure_and_set_lumetri(app, "hsl_hue", json!(hue), true);
                        ensure_and_set_lumetri(app, "hsl_hue_range", json!(range), true);
                        ensure_and_set_lumetri(app, "hsl_sat", json!(sat), true);
                        app.ui.status = format!("HSL Qualifier active: {lbl}");
                    }
                }
                if ui.button("Toggle Mask Overlay").clicked() {
                    ensure_and_set_lumetri(app, "hsl_show_mask", json!(3u32), false);
                }
                if ui.button("Mask Off").clicked() {
                    ensure_and_set_lumetri(app, "hsl_show_mask", json!(0u32), false);
                }
            });
        }
        "curves" => {
            ui.horizontal_wrapped(|ui| {
                if royal_button(ui, "Filmic S-Curve").clicked() {
                    ensure_and_set_lumetri(app, "contrast", json!(28.0), false);
                    ensure_and_set_lumetri(app, "shadows", json!(-14.0), false);
                    ensure_and_set_lumetri(app, "highlights", json!(14.0), false);
                }
                if ui.button("Faded Film Lift").clicked() {
                    ensure_and_set_lumetri(app, "faded_film", json!(26.0), false);
                    ensure_and_set_lumetri(app, "blacks", json!(18.0), false);
                }
                if ui.button("High-Key Crisp").clicked() {
                    ensure_and_set_lumetri(app, "exposure", json!(0.5), false);
                    ensure_and_set_lumetri(app, "whites", json!(22.0), false);
                    ensure_and_set_lumetri(app, "sharpen", json!(20.0), false);
                }
            });
        }
        _ => {
            egui::ScrollArea::horizontal().id_salt("kalantra.color.wheels").show(ui, |ui| {
                ui.horizontal(|ui| {
                    let rad = ((ui.available_width() / 5.0 - 72.0) * 0.4).clamp(28.0, 38.0);
                for (title, tint_param, luma_param) in [
                    ("LIFT", "wheel_shadows", "wheel_shadows_l"),
                    ("SHADOWS", "wheel_shadows", "shadows"),
                    ("GAMMA", "wheel_midtones", "wheel_midtones_l"),
                    ("GAIN", "wheel_highlights", "wheel_highlights_l"),
                    ("OFFSET", "wheel_midtones", "exposure"),
                ] {
                    let cur_pt = read_lumetri_point(app, tint_param);
                    let cur_luma = read_lumetri_float(app, luma_param, 0.0);
                    let (r, center) = draw_hue_wheel(ui, title, rad, cur_pt);
                    if (r.clicked() || r.dragged())
                        && let Some(pos) = r.interact_pointer_pos()
                    {
                        let dx = ((pos.x - center.x) / rad).clamp(-1.0, 1.0);
                        let dy = ((center.y - pos.y) / rad).clamp(-1.0, 1.0);
                        if title == "OFFSET" || title == "SHADOWS" {
                            ensure_and_set_lumetri(app, luma_param, json!(if title == "OFFSET" { dy * 1.5 } else { dy * 40.0 }), true);
                        } else {
                            ensure_and_set_lumetri(app, tint_param, json!([dx, dy]), true);
                        }
                    }
                    ui.vertical(|ui| {
                        ui.add_space(18.0);
                        if ui.small_button("↺").on_hover_text(format!("Reset {title}")).clicked() {
                            if title == "OFFSET" || title == "SHADOWS" {
                                ensure_and_set_lumetri(app, luma_param, json!(0.0), false);
                            } else {
                                ensure_and_set_lumetri(app, tint_param, json!([0.0, 0.0]), false);
                            }
                        }
                        ui.label(RichText::new(format!("X {:+.2}", cur_pt[0])).size(9.0).color(Color32::from_rgb(230, 100, 100)));
                        ui.label(RichText::new(format!("Y {:+.2}", cur_pt[1])).size(9.0).color(Color32::from_rgb(100, 215, 130)));
                        ui.label(RichText::new(format!("L {:+.1}", cur_luma)).size(9.0).color(Color32::from_rgb(100, 170, 240)));
                    });
                    ui.add_space(8.0);
                }
            });
            });
        }
    }
}
