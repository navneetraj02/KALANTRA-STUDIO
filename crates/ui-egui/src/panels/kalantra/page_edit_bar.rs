//! Page 05 — Pro Cut / Edit Studio Bar:
//! Direct Import Video/Image/Audio/Music icons, Timeline Zoom In/Out/Fit, Edit operations,
//! Live Clip Crop controls (`kalantra.clip.crop`), Quick Vector Shapes, and Keyframe Speed Curve Graph.

use egui::{Color32, CornerRadius, Pos2, RichText, Stroke, Vec2};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button};

fn run(app: &mut FilmcraftApp, ctx: &egui::Context, cmd: &str, params: serde_json::Value) {
    if matches!(cmd, "sequence.addEdit" | "edit.rippleDelete" | "graphics.newShape" | "graphics.newText" | "clip.speedDuration" | "clip.frameHold") {
        let _ = super::ensure_clip_ready(app);
    }
    if let Err(e) = crate::menus::invoke(app, ctx, cmd, params) {
        app.ui.status = e;
    }
}

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();

    // Row 1: Import Media Icons + Timeline Edit + Zoom In/Out/Fit
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("05 · EDIT").strong().size(11.5).color(pal::GOLD_BRIGHT));
        ui.separator();

        if gold_button(ui, "⊞ Import Video / Image / Audio").clicked() {
            run(app, &ctx, "file.import", json!({}));
        }
        if royal_button(ui, "✦ AI Generate Asset").clicked() {
            super::switch_page(app, super::KalantraPage::Generative);
        }

        ui.separator();
        if ui.button("↶ Undo").clicked() {
            run(app, &ctx, "edit.undo", json!({}));
        }
        if ui.button("↷ Redo").clicked() {
            run(app, &ctx, "edit.redo", json!({}));
        }
        if ui.button("✂ Split (⌘K)").clicked() {
            run(app, &ctx, "sequence.addEdit", json!({}));
        }
        if ui.button("⌫ Ripple Del").clicked() {
            run(app, &ctx, "edit.rippleDelete", json!({}));
        }
        if ui.button("Insert (,)").clicked() {
            run(app, &ctx, "source.insert", json!({}));
        }
        if ui.button("Overwrite (.)").clicked() {
            run(app, &ctx, "source.overwrite", json!({}));
        }

        ui.separator();
        ui.label(RichText::new("Zoom:").small().color(Color32::GRAY));
        if ui.button("－ Out").on_hover_text("Zoom Out Timeline (-)").clicked() {
            run(app, &ctx, "view.zoomOut", json!({}));
        }
        if ui.button("＋ In").on_hover_text("Zoom In Timeline (=)").clicked() {
            run(app, &ctx, "view.zoomIn", json!({}));
        }
        if ui.button("⊡ Fit").on_hover_text("Fit Sequence (\\)").clicked() {
            run(app, &ctx, "view.zoomToSequence", json!({}));
        }

        ui.separator();
        if ui.button(if app.ui.program.multicam { "Multicam: ON" } else { "Multicam" }).clicked() {
            run(app, &ctx, "multicam.toggleView", json!({}));
        }
    });

    ui.add_space(4.0);

    // Row 2: Live Image/Video Crop Inspector + Quick Shapes + Keyframe Ease Curve Graph
    let left_crop_w = (ui.available_width() - 260.0).max(320.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(left_crop_w, 56.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Crop Frame:").strong().size(11.0).color(pal::ROYAL_BLUE_BRIGHT));
                let mut commit = false;
                for (lbl, val) in [
                    ("L%", &mut app.ui.kalantra.crop_left),
                    ("T%", &mut app.ui.kalantra.crop_top),
                    ("R%", &mut app.ui.kalantra.crop_right),
                    ("B%", &mut app.ui.kalantra.crop_bottom),
                ] {
                    ui.label(lbl);
                    let dr = ui.add(egui::DragValue::new(val).speed(0.5).range(0.0..=45.0).suffix("%"));
                    if dr.drag_stopped() || (dr.changed() && !dr.dragged()) {
                        commit = true;
                    }
                }
                if ui.small_button("Apply Crop").clicked() || commit {
                    let clip = super::ensure_clip_ready(app);
                    let _ = app.session.execute(
                        "kalantra.clip.crop",
                        json!({
                            "clip": clip,
                            "left": app.ui.kalantra.crop_left,
                            "top": app.ui.kalantra.crop_top,
                            "right": app.ui.kalantra.crop_right,
                            "bottom": app.ui.kalantra.crop_bottom,
                            "zoom": true,
                        }),
                    );
                }
                if ui.small_button("9:16 Crop").clicked() {
                    let clip = super::ensure_clip_ready(app);
                    app.ui.kalantra.crop_left = 21.8;
                    app.ui.kalantra.crop_right = 21.8;
                    app.ui.kalantra.crop_top = 0.0;
                    app.ui.kalantra.crop_bottom = 0.0;
                    let _ = app.session.execute("kalantra.clip.crop", json!({"clip": clip, "left": 21.8, "top": 0.0, "right": 21.8, "bottom": 0.0, "zoom": true}));
                }
                if ui.small_button("Reset Crop").clicked() {
                    let clip = super::ensure_clip_ready(app);
                    app.ui.kalantra.crop_left = 0.0;
                    app.ui.kalantra.crop_top = 0.0;
                    app.ui.kalantra.crop_right = 0.0;
                    app.ui.kalantra.crop_bottom = 0.0;
                    let _ = app.session.execute("kalantra.clip.crop", json!({"clip": clip, "left": 0.0, "top": 0.0, "right": 0.0, "bottom": 0.0, "zoom": false}));
                }
            });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Quick Overlay:").strong().size(11.0).color(pal::GOLD));
                for (lbl, shape, sides) in [
                    ("□ Rect", "rectangle", 4),
                    ("◯ Circle", "ellipse", 4),
                    ("△ Triangle", "polygon", 3),
                    ("⬡ Hex", "polygon", 6),
                ] {
                    if ui.small_button(lbl).clicked() {
                        run(app, &ctx, "graphics.newShape", json!({"shape": shape, "sides": sides, "seconds": 5.0}));
                    }
                }
                if ui.small_button("T Title").clicked() {
                    run(app, &ctx, "graphics.newText", json!({"text": "KALANTRA TITLE"}));
                }
                if ui.small_button("Speed…").clicked() {
                    run(app, &ctx, "clip.speedDuration", json!({}));
                }
                if ui.small_button("Hold Frame").clicked() {
                    run(app, &ctx, "clip.frameHold", json!({}));
                }
            });
        });

        // Right: Live Clip Speed & Retime Quick Controls
        ui.allocate_ui_with_layout(Vec2::new(244.0, 56.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            let cur_speed = super::ensure_clip_ready(app)
                .and_then(|cid| app.session.active_sequence().and_then(|q| q.find_item(filmcraft_project::ClipId(cid))).map(|(_, it)| it.speed))
                .unwrap_or(100.0);
            ui.label(RichText::new(format!("RETIME / SPEED: {:.0}%", cur_speed)).strong().size(10.0).color(pal::GOLD_BRIGHT));
            ui.horizontal_wrapped(|ui| {
                for (lbl, sp, rev) in [("0.5x", 50.0, false), ("1x", 100.0, false), ("1.5x", 150.0, false), ("2x", 200.0, false), ("Rev", 100.0, true)] {
                    if ui.small_button(lbl).clicked()
                        && let Some(cid) = super::ensure_clip_ready(app)
                    {
                        let _ = app.session.execute("clip.speedDuration", json!({"clips": [cid], "speed": sp, "reverse": rev}));
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.small_button("Effect Controls").clicked() {
                    app.show_panel(crate::dock::PanelKind::EffectControls);
                }
                if ui.small_button("History").clicked() {
                    app.show_panel(crate::dock::PanelKind::History);
                }
            });
        });
    });
}
