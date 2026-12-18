//! Page 10 — Motion Graphics, Shapes, Vectors & Keyframe Animation Studio:
//! Typography layers, Lower Thirds, Polygons (Triangle/Pentagon/Star/Hex/Octagon),
//! Alignment, and Essential Graphics / Properties access.

use egui::{Color32, RichText};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button};

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("10 · MOTION, SHAPES & VECTORS").strong().size(11.5).color(pal::GOLD_BRIGHT));
        ui.separator();
        if gold_button(ui, "+ Title Layer").clicked() {
            let _ = crate::menus::invoke(app, &ctx, "graphics.newText", json!({"text": "KALANTRA TITLE"}));
        }
        if royal_button(ui, "+ Lower Third").clicked() {
            let _ = crate::menus::invoke(app, &ctx, "graphics.newText", json!({"text": "Speaker Name · Creative Director"}));
        }
        if royal_button(ui, "+ Glow Title FX").clicked() {
            let _ = crate::menus::invoke(app, &ctx, "graphics.newText", json!({"text": "NEON GLOW"}));
            let _ = app.session.execute("effects.apply", json!({"effect": "edge_glow"}));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Essential Graphics").clicked() {
                app.show_panel(crate::dock::PanelKind::EssentialGraphics);
            }
            if ui.button("Properties").clicked() {
                app.show_panel(crate::dock::PanelKind::Properties);
            }
        });
    });

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Vectors:").small().color(Color32::GRAY));
        for (lbl, shape, sides) in [
            ("□ Rectangle", "rectangle", 4),
            ("◯ Ellipse / Circle", "ellipse", 4),
            ("△ Triangle", "polygon", 3),
            ("⬠ Pentagon / Star", "polygon", 5),
            ("⬡ Hexagon", "polygon", 6),
            ("⬢ Octagon", "polygon", 8),
        ] {
            if ui.button(lbl).clicked() {
                let _ = crate::menus::invoke(app, &ctx, "graphics.newShape", json!({"shape": shape, "sides": sides, "seconds": 5.0}));
            }
        }
        ui.separator();
        if ui.button("Center H").clicked() {
            let _ = crate::menus::invoke(app, &ctx, "graphics.alignFrame.hcenter", json!({}));
        }
        if ui.button("Center V").clicked() {
            let _ = crate::menus::invoke(app, &ctx, "graphics.alignFrame.vcenter", json!({}));
        }
        if ui.button("+ 3D Tilt").clicked()
            && let Some(cid) = super::ensure_clip_ready(app)
        {
            let _ = app.session.execute("effects.apply", json!({"clips": [cid], "effect": "basic_3d"}));
        }
        if ui.button("+ Drop Shadow").clicked()
            && let Some(cid) = super::ensure_clip_ready(app)
        {
            let _ = app.session.execute("effects.apply", json!({"clips": [cid], "effect": "drop_shadow"}));
        }
    });
}
