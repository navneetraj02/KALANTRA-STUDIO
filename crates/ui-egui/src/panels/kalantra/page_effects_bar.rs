//! Page 06 — Pro Effects, Transitions, Animations, Vectors & Macros Studio Bar:
//! Categorized access to 85+ built-in Transitions, Glows, Glitch/RGB, Film/Retro, Distortion,
//! Keying, Vector Shapes, Animations, and Custom Macros.

use egui::{Color32, RichText};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button};

fn apply(app: &mut FilmcraftApp, effect: &str) {
    let Some(clip) = super::ensure_clip_ready(app) else {
        return;
    };
    match app.session.execute("effects.apply", json!({"clips": [clip], "effect": effect})) {
        Ok(_) => app.ui.status = format!("Applied {effect} to clip #{clip}"),
        Err(e) => app.ui.status = e.to_string(),
    }
}

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("06 · EFFECTS & TRANSITIONS").strong().size(11.5).color(pal::GOLD_BRIGHT));
        ui.separator();
        for (id, label) in [
            ("transitions", "Transitions"),
            ("blur_glow", "Blur & Glow"),
            ("stylize", "Stylize & Glitch"),
            ("distort", "Distort & 3D"),
            ("shapes", "Shapes & Vectors"),
            ("macros", "Saved Macros"),
        ] {
            let active = app.ui.kalantra.effects_cat_tab == id;
            if ui
                .selectable_label(active, RichText::new(label).strong().color(if active { pal::GOLD_BRIGHT } else { Color32::WHITE }))
                .clicked()
            {
                app.ui.kalantra.effects_cat_tab = id.into();
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Effect Controls").clicked() {
                app.show_panel(crate::dock::PanelKind::EffectControls);
            }
            if ui.button("Full 85+ Catalog").clicked() {
                app.show_panel(crate::dock::PanelKind::Effects);
            }
        });
    });

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        match app.ui.kalantra.effects_cat_tab.as_str() {
            "blur_glow" => {
                for (lbl, eff) in [
                    ("Gaussian Blur", "gaussian_blur"),
                    ("Directional Blur", "directional_blur"),
                    ("Camera Blur", "camera_blur"),
                    ("Edge Glow", "edge_glow"),
                    ("Lens Flare", "lens_flare"),
                    ("Volumetric Rays", "volumetric_rays"),
                    ("Unsharp Mask", "unsharp_mask"),
                    ("Sharpen", "sharpen"),
                ] {
                    if royal_button(ui, lbl).clicked() {
                        apply(app, eff);
                    }
                }
            }
            "stylize" => {
                for (lbl, eff) in [
                    ("RGB Split Glitch", "rgb_split"),
                    ("Film Grain", "film_grain"),
                    ("Color Pass", "color_pass"),
                    ("Black & White", "black_white"),
                    ("Ultra Chroma Key", "ultra_key"),
                    ("Drop Shadow", "drop_shadow"),
                    ("Median Smooth", "median"),
                    ("Vignette Grade", "lumetri"),
                ] {
                    if royal_button(ui, lbl).clicked() {
                        apply(app, eff);
                    }
                }
            }
            "distort" => {
                for (lbl, eff) in [
                    ("Mirror Reflect", "mirror"),
                    ("Twirl Vortex", "twirl"),
                    ("Wave Warp", "wave_warp"),
                    ("Lens Distortion", "lens_distortion"),
                    ("Basic 3D Tilt", "basic_3d"),
                    ("Transform / Shake", "transform"),
                    ("Crop Frame", "crop"),
                    ("Horizontal Flip", "horizontal_flip"),
                    ("Vertical Flip", "vertical_flip"),
                ] {
                    if royal_button(ui, lbl).clicked() {
                        apply(app, eff);
                    }
                }
            }
            "shapes" => {
                for (lbl, shape, sides) in [
                    ("□ Rectangle", "rectangle", 4),
                    ("◯ Circle / Ellipse", "ellipse", 4),
                    ("△ Triangle", "polygon", 3),
                    ("⬠ Pentagon / Star", "polygon", 5),
                    ("⬡ Hexagon", "polygon", 6),
                    ("⬢ Octagon", "polygon", 8),
                ] {
                    if gold_button(ui, lbl).clicked() {
                        let _ = crate::menus::invoke(app, &ctx, "graphics.newShape", json!({"shape": shape, "sides": sides, "seconds": 5.0}));
                    }
                }
                if royal_button(ui, "T Title Overlay").clicked() {
                    let _ = crate::menus::invoke(app, &ctx, "graphics.newText", json!({"text": "KALANTRA"}));
                }
            }
            "macros" => {
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.effect_macro_name).hint_text("Macro name…").desired_width(120.0));
                if gold_button(ui, "Save Current Stack as Macro").clicked() && !app.ui.kalantra.effect_macro_name.trim().is_empty() {
                    let _ = app.session.execute("kalantra.effects.saveMacro", json!({"name": app.ui.kalantra.effect_macro_name}));
                    app.ui.kalantra.effect_macro_name.clear();
                }
                for mac in app.session.project.studio.effect_macros.clone() {
                    if royal_button(ui, &mac.name).clicked() {
                        for eff in &mac.effect_ids {
                            apply(app, eff);
                        }
                    }
                }
            }
            _ => {
                // Transitions tab (default)
                for (lbl, tr) in [
                    ("Cross Dissolve", "cross_dissolve"),
                    ("Dip to Black", "dip_to_black"),
                    ("Dip to White", "dip_to_white"),
                    ("Film Dissolve", "film_dissolve"),
                    ("Push Slide", "push"),
                    ("Wipe", "wipe"),
                    ("Iris Circle", "iris_round"),
                    ("Iris Diamond", "iris_diamond"),
                    ("Page Peel", "page_peel"),
                    ("Clock Wipe", "clock_wipe"),
                    ("Constant Power (Audio)", "constant_power"),
                ] {
                    if gold_button(ui, lbl).clicked() {
                        apply(app, tr);
                    }
                }
            }
        }
    });
}
