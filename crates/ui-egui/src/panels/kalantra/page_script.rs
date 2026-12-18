//! Page 11 — Script, Breakdown & Storyboard Studio:
//! - Lined Script panel (`crate::panels::script::show`)
//! - Screenplay & Breakdown tab (Scene Heading / Action / Character / Dialogue / Parenthetical / Transition,
//!   Auto-Breakdown extracting scenes, characters, and estimated runtime)
//! - Storyboard & Shot List tab (Generate Storyboard from Script, camera angle & shot size metadata,
//!   director approval workflow, and 1-click AI generative shot insertion into timeline)

use std::collections::BTreeSet;

use egui::{Color32, Rect, RichText, Vec2};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let mut top = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(rect.min, Vec2::new(rect.width(), 44.0))));
    top.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(RichText::new("11 · Script, Breakdown & Storyboard").strong().size(17.0).color(pal::GOLD_BRIGHT));
        ui.add_space(14.0);
        for (id, label) in [
            ("lined", "Lined Script"),
            ("screenplay", "Screenplay & Breakdown"),
            ("storyboard", "Storyboard & Shot List"),
        ] {
            let active = app.ui.kalantra.script_tab == id;
            if ui
                .selectable_label(
                    active,
                    RichText::new(label).strong().color(if active { pal::GOLD_BRIGHT } else { Color32::WHITE }),
                )
                .clicked()
            {
                app.ui.kalantra.script_tab = id.into();
            }
        }
    });

    let body_rect = Rect::from_min_max(egui::pos2(rect.left(), rect.top() + 44.0), rect.max);
    if app.ui.kalantra.script_tab == "lined" {
        crate::panels::script::show(app, ui, body_rect);
        return;
    }

    let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body_rect.shrink(10.0)));
    if app.ui.kalantra.script_tab == "screenplay" {
        show_screenplay(app, &mut body_ui);
    } else {
        show_storyboard(app, &mut body_ui);
    }
}

fn show_screenplay(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    studio_card(ui, "Screenplay Composer & Auto-Breakdown", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Element:");
            egui::ComboBox::from_id_salt("script.block.kind")
                .selected_text(&app.ui.kalantra.script_block_kind)
                .show_ui(ui, |ui| {
                    for k in ["SceneHeading", "Action", "Character", "Dialogue", "Parenthetical", "Transition"] {
                        ui.selectable_value(&mut app.ui.kalantra.script_block_kind, k.into(), k);
                    }
                });
            ui.label("Scene:");
            ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.script_scene_tag).desired_width(64.0));
            ui.label("Text:");
            ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.script_block_text).desired_width(300.0));
            if royal_button(ui, "Add Element").clicked() {
                let _ = app.session.execute(
                    "kalantra.script.addBlock",
                    json!({
                        "kind": app.ui.kalantra.script_block_kind,
                        "sceneTag": app.ui.kalantra.script_scene_tag,
                        "text": app.ui.kalantra.script_block_text,
                    }),
                );
                app.ui.kalantra.script_block_text.clear();
                app.ui.status = "Added screenplay element".into();
            }
            if gold_button(ui, "Auto-Breakdown").clicked() {
                match app.session.execute("kalantra.script.autoBreakdown", json!({})) {
                    Ok(res) => {
                        let sc = res.get("scenes").and_then(serde_json::Value::as_array).map_or(0, Vec::len);
                        let ch = res.get("characters").and_then(serde_json::Value::as_array).map_or(0, Vec::len);
                        app.ui.status = format!("Script breakdown: {sc} scenes, {ch} characters detected");
                    }
                    Err(e) => app.ui.status = e.to_string(),
                }
            }
            if royal_button(ui, "Generate Storyboard from Script").clicked() {
                match app.session.execute("kalantra.storyboard.generateFromScript", json!({})) {
                    Ok(res) => {
                        let created = res.get("created").and_then(serde_json::Value::as_u64).unwrap_or(0);
                        app.ui.status = format!("Generated {created} storyboard panel(s) from script");
                        app.ui.kalantra.script_tab = "storyboard".into();
                    }
                    Err(e) => app.ui.status = e.to_string(),
                }
            }
        });
    });
    ui.add_space(6.0);

    ui.columns(2, |cols| {
        studio_card(&mut cols[0], "Formatted Script Pages", |ui| {
            let blocks = app.session.project.studio.screenplay.blocks.clone();
            egui::ScrollArea::vertical().id_salt("script.pages").max_height(420.0).show(ui, |ui| {
                if blocks.is_empty() {
                    ui.label(RichText::new("No screenplay blocks yet — add Scene Headings, Action, Character & Dialogue lines above.").color(Color32::GRAY));
                }
                for b in &blocks {
                    let (indent, color, bold) = match b.kind.as_str() {
                        "SceneHeading" => (0.0, pal::GOLD_BRIGHT, true),
                        "Character" => (110.0, pal::ROYAL_BLUE_BRIGHT, true),
                        "Dialogue" => (64.0, Color32::WHITE, false),
                        "Parenthetical" => (86.0, Color32::LIGHT_GRAY, false),
                        "Transition" => (170.0, pal::GOLD, true),
                        _ => (0.0, Color32::from_rgb(218, 224, 240), false),
                    };
                    ui.horizontal(|ui| {
                        ui.add_space(indent);
                        let rt = RichText::new(format!("[{}] {}", b.scene_tag, b.text)).color(color);
                        ui.label(if bold { rt.strong() } else { rt });
                    });
                }
            });
        });

        studio_card(&mut cols[1], "Scene, Character & Runtime Breakdown", |ui| {
            let blocks = &app.session.project.studio.screenplay.blocks;
            let scenes: BTreeSet<&str> = blocks.iter().map(|b| b.scene_tag.as_str()).collect();
            let mut characters: BTreeSet<String> = BTreeSet::new();
            for b in blocks {
                for ch in &b.characters {
                    if !ch.trim().is_empty() {
                        characters.insert(ch.clone());
                    }
                }
                if b.kind == "Character" && !b.text.trim().is_empty() {
                    characters.insert(b.text.trim().to_uppercase());
                }
            }
            let total_secs: f64 = blocks.iter().map(|b| b.est_seconds).sum();
            let est_pages = (blocks.len() as f64 / 8.0).max(0.0);
            ui.label(
                RichText::new(format!(
                    "Scenes: {} · Characters: {} · Blocks: {} · Est. Pages: {:.1} · Runtime: {:.1}s",
                    scenes.len(),
                    characters.len(),
                    blocks.len(),
                    est_pages,
                    total_secs
                ))
                .strong()
                .color(pal::ROYAL_BLUE_BRIGHT),
            );
            ui.add_space(6.0);
            if !characters.is_empty() {
                ui.label(RichText::new("Cast / Characters:").strong().color(pal::GOLD));
                ui.horizontal_wrapped(|ui| {
                    for c in &characters {
                        ui.label(RichText::new(format!("[{c}]")).color(Color32::WHITE));
                    }
                });
                ui.add_space(6.0);
            }
            ui.label(RichText::new("Scene Breakdown:").strong().color(pal::GOLD));
            egui::ScrollArea::vertical().id_salt("script.scenes").max_height(310.0).show(ui, |ui| {
                for sc in scenes {
                    let count = blocks.iter().filter(|b| b.scene_tag == sc).count();
                    let secs: f64 = blocks.iter().filter(|b| b.scene_tag == sc).map(|b| b.est_seconds).sum();
                    ui.label(format!("• Scene {sc}: {count} block(s) (~{secs:.0}s)"));
                }
            });
        });
    });
}

fn show_storyboard(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    studio_card(ui, "Storyboard Shot Card Composer & Script Sync", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Scene:");
            ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.sb_scene).desired_width(48.0));
            ui.label("Shot:");
            ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.sb_shot).desired_width(48.0));
            ui.label("Title:");
            ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.sb_title).desired_width(210.0));
            ui.label("Size:");
            egui::ComboBox::from_id_salt("sb.size")
                .selected_text(&app.ui.kalantra.sb_size)
                .show_ui(ui, |ui| {
                    for s in ["EWS", "WS", "MS", "MCU", "CU", "ECU", "OTS", "POV"] {
                        ui.selectable_value(&mut app.ui.kalantra.sb_size, s.into(), s);
                    }
                });
            ui.label("Angle:");
            egui::ComboBox::from_id_salt("sb.angle")
                .selected_text(&app.ui.kalantra.sb_angle)
                .show_ui(ui, |ui| {
                    for a in ["Eye Level", "Low Angle", "High Angle", "Dutch", "Overhead", "Tracking"] {
                        ui.selectable_value(&mut app.ui.kalantra.sb_angle, a.into(), a);
                    }
                });
            if royal_button(ui, "Add Shot Card").clicked() {
                let _ = app.session.execute(
                    "kalantra.storyboard.addPanel",
                    json!({
                        "scene": app.ui.kalantra.sb_scene,
                        "shot": app.ui.kalantra.sb_shot,
                        "title": app.ui.kalantra.sb_title,
                        "size": app.ui.kalantra.sb_size,
                        "angle": app.ui.kalantra.sb_angle,
                    }),
                );
                app.ui.status = "Added storyboard shot card".into();
            }
            if gold_button(ui, "Sync Shots from Script").clicked() {
                match app.session.execute("kalantra.storyboard.generateFromScript", json!({})) {
                    Ok(res) => {
                        let n = res.get("created").and_then(serde_json::Value::as_u64).unwrap_or(0);
                        app.ui.status = format!("Generated {n} storyboard card(s) from script");
                    }
                    Err(e) => app.ui.status = e.to_string(),
                }
            }
        });
    });
    ui.add_space(6.0);

    let panels = app.session.project.studio.screenplay.storyboard.clone();
    if panels.is_empty() {
        studio_card(ui, "Shot List", |ui| {
            ui.label(RichText::new("No storyboard cards yet — add a shot card or click Sync Shots from Script.").color(Color32::GRAY));
        });
        return;
    }

    egui::ScrollArea::vertical().id_salt("script.storyboard.grid").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for panel in &panels {
                egui::Frame::new()
                    .fill(pal::PANEL_BLACK)
                    .stroke(egui::Stroke::new(1.0, if panel.approved { pal::GOLD } else { pal::BORDER_ROYAL }))
                    .corner_radius(6.0)
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.set_width(248.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Sc {} · Shot {}", panel.scene_number, panel.shot_number)).strong().color(pal::GOLD_BRIGHT));
                            if panel.approved {
                                ui.label(RichText::new("✓ Approved").small().color(Color32::from_rgb(130, 230, 150)));
                            }
                        });
                        ui.label(RichText::new(&panel.title).strong().color(Color32::WHITE));
                        ui.label(RichText::new(format!("{} · {} · {:.1}s", panel.shot_size, panel.camera_angle, panel.duration_sec)).small().color(pal::ROYAL_BLUE_BRIGHT));
                        if !panel.notes.is_empty() {
                            ui.label(RichText::new(&panel.notes).small().color(Color32::LIGHT_GRAY));
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if royal_button(ui, if panel.approved { "Approved ✓" } else { "Approve Shot" }).clicked() {
                                let _ = app.session.execute("kalantra.storyboard.approve", json!({"id": panel.id}));
                                app.ui.status = format!("Approved Sc {} Shot {}", panel.scene_number, panel.shot_number);
                            }
                            if gold_button(ui, "Generate & Insert").clicked() {
                                match app.session.execute(
                                    "kalantra.gen.generate",
                                    json!({
                                        "modality": "Video",
                                        "prompt": format!("{} ({} {})", panel.title, panel.shot_size, panel.camera_angle),
                                        "duration": panel.duration_sec,
                                        "insert": true,
                                    }),
                                ) {
                                    Ok(_) => app.ui.status = format!("Generated & inserted AI shot for {}", panel.title),
                                    Err(e) => app.ui.status = e.to_string(),
                                }
                            }
                        });
                    });
            }
        });
    });
}
