//! Page 03 — Media Ingest, Asset Library & Capture:
//! Three-column studio with File Browser, Project Asset Library, Proxy & SHA-256 Integrity,
//! Camera Reel/Slate/RAW Debayer Metadata, and LED L/R Audio + Voiceover Input Monitor.

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Stroke, Vec2};
use filmcraft_project::ItemKind;
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let top_h = 46.0;
    let top_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_h));
    let body_rect = Rect::from_min_max(egui::pos2(rect.left(), top_rect.bottom()), rect.max);

    ui.painter().rect_filled(top_rect, CornerRadius::ZERO, pal::CHROME_BLACK);
    ui.painter().line_segment(
        [Pos2::new(top_rect.left(), top_rect.bottom() - 0.5), Pos2::new(top_rect.right(), top_rect.bottom() - 0.5)],
        Stroke::new(1.0, Color32::from_rgb(38, 43, 54)),
    );
    let mut top_ui = ui.new_child(egui::UiBuilder::new().max_rect(top_rect.shrink2(Vec2::new(12.0, 6.0))));
    top_ui.horizontal_centered(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("03 · MEDIA INGEST, ASSET LIBRARY & CAPTURE").strong().size(13.5).color(Color32::WHITE));
            ui.label(RichText::new("Ingest footage, metadata logging, proxy generation & audio capture").size(10.0).color(Color32::GRAY));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if gold_button(ui, "Generate Proxies").clicked() {
                let ids: Vec<u64> = app.session.project.items.iter().filter_map(|(id, it)| matches!(it.kind, ItemKind::Media(_)).then_some(id.0)).collect();
                match app.session.execute("project.createProxies", json!({"items": ids})) {
                    Ok(_) => app.ui.status = "Proxy generation queued for project media".into(),
                    Err(e) => app.ui.status = e.to_string(),
                }
            }
            if ui.button("New Bin").clicked() {
                let _ = app.session.execute("file.newBin", json!({"name": "New Bin"}));
            }
            if ui.button("+ Color Matte").clicked() {
                let ctx = ui.ctx().clone();
                let _ = crate::menus::invoke(app, &ctx, "file.newColorMatte", json!({}));
            }
            if ui.button("+ Bars & Tone").clicked() {
                let ctx = ui.ctx().clone();
                let _ = crate::menus::invoke(app, &ctx, "file.newBarsAndTone", json!({}));
            }
            if royal_button(ui, "+ Import Files…").clicked() {
                let ctx = ui.ctx().clone();
                let _ = crate::menus::invoke(app, &ctx, "file.import", json!({}));
            }
        });
    });

    let left_w = (body_rect.width() * 0.28).clamp(220.0, 360.0);
    let mid_w = (body_rect.width() * 0.37).clamp(280.0, 500.0);
    let left_rect = Rect::from_min_size(body_rect.min, Vec2::new(left_w, body_rect.height()));
    let mid_rect = Rect::from_min_size(Pos2::new(left_rect.right(), body_rect.top()), Vec2::new(mid_w, body_rect.height()));
    let right_rect = Rect::from_min_max(Pos2::new(mid_rect.right(), body_rect.top()), body_rect.max);

    let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect));
    crate::panels::media_browser::show(app, &mut left_ui);

    let mut mid_ui = ui.new_child(egui::UiBuilder::new().max_rect(mid_rect));
    crate::panels::project::show(app, &mut mid_ui, crate::panels::project::Panel::Main);

    let mut right_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect.shrink(8.0)));
    egui::ScrollArea::vertical().id_salt("kalantra.media.right").show(&mut right_ui, |ui| {
        studio_card(ui, "Proxy Status, Checksum & Media Integrity", |ui| {
            let mut total = 0usize;
            let mut proxies = 0usize;
            let mut offline = 0usize;
            let mut rows = Vec::new();
            for (id, item) in &app.session.project.items {
                if let ItemKind::Media(m) = &item.kind {
                    total += 1;
                    if m.proxy.is_some() {
                        proxies += 1;
                    }
                    if m.offline {
                        offline += 1;
                    }
                    let tags = app.session.project.studio.media_tags.get(&id.0).cloned().unwrap_or_default();
                    let meta = app.session.project.studio.media_meta.get(&id.0).cloned().unwrap_or_default();
                    rows.push((id.0, item.name.clone(), m.info.container.clone(), m.proxy.is_some(), m.offline, tags, meta));
                }
            }
            ui.label(RichText::new(format!("Assets: {total} · Proxies Ready: {proxies} · Offline: {offline}")).color(pal::ROYAL_BLUE_BRIGHT));
            if offline > 0 && royal_button(ui, "Relink Offline Media…").clicked() {
                let ctx = ui.ctx().clone();
                let _ = crate::menus::invoke(app, &ctx, "project.linkMedia", json!({}));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Tag:");
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.media_tag_input).hint_text("e.g. A-Cam, B-Roll").desired_width(120.0));
                if ui.button("Tag Selected").clicked() && !app.ui.kalantra.media_tag_input.trim().is_empty() {
                    let tag = app.ui.kalantra.media_tag_input.clone();
                    for id in app.session.state.project_selection.clone() {
                        let _ = app.session.execute("kalantra.media.tag", json!({"item": id.0, "tag": tag}));
                    }
                    app.ui.kalantra.media_tag_input.clear();
                }
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                for (id, name, codec, has_proxy, is_offline, tags, meta) in rows {
                    let status = if is_offline { "OFFLINE" } else if has_proxy { "PROXY OK" } else { "ONLINE" };
                    let color = if is_offline { Color32::LIGHT_RED } else if has_proxy { pal::GOLD_BRIGHT } else { Color32::from_rgb(100, 220, 140) };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(status).size(10.0).strong().color(color));
                        ui.label(format!("{name} ({codec})"));
                        if meta.checksum_verified {
                            ui.label(RichText::new("✓ SHA-256").size(10.0).color(Color32::LIGHT_GREEN));
                        }
                        if !tags.is_empty() {
                            ui.label(RichText::new(format!("[{}]", tags.join(", "))).size(10.0).color(pal::ROYAL_BLUE_BRIGHT));
                        }
                        if ui.small_button("Open").clicked() {
                            let _ = app.session.execute("source.open", json!({"item": id}));
                        }
                        if ui.small_button("Verify").clicked() {
                            let _ = app.session.execute("kalantra.media.verifyChecksum", json!({"item": id}));
                        }
                    });
                }
            });
        });

        ui.add_space(6.0);
        studio_card(ui, "Camera Reel, Slate & RAW Debayer Metadata", |ui| {
            ui.horizontal(|ui| {
                ui.label("Reel:");
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.media_reel_draft).desired_width(50.0));
                ui.label("Scene:");
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.media_scene_draft).desired_width(40.0));
                ui.label("Take:");
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.media_take_draft).desired_width(36.0));
                ui.label("Slate:");
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.media_slate_draft).desired_width(48.0));
            });
            ui.horizontal(|ui| {
                ui.label("RAW Debayer:");
                egui::ComboBox::from_id_salt("media.debayer").selected_text(&app.ui.kalantra.media_debayer).show_ui(ui, |ui| {
                    for d in ["Full Quality", "Half Res Good", "Quarter Res Fast"] {
                        ui.selectable_value(&mut app.ui.kalantra.media_debayer, d.into(), d);
                    }
                });
                if royal_button(ui, "Apply to Selected").clicked() {
                    for id in app.session.state.project_selection.clone() {
                        let _ = app.session.execute(
                            "kalantra.media.setMeta",
                            json!({
                                "item": id.0,
                                "reel": app.ui.kalantra.media_reel_draft,
                                "scene": app.ui.kalantra.media_scene_draft,
                                "take": app.ui.kalantra.media_take_draft,
                                "slate": app.ui.kalantra.media_slate_draft,
                                "debayer": app.ui.kalantra.media_debayer,
                            }),
                        );
                    }
                    app.ui.status = "Updated camera/slate metadata on selected asset(s)".into();
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Watch Folder:");
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.watch_folder_draft).hint_text("/Volumes/CameraCards…").desired_width(140.0));
                if ui.button("Add Watch").clicked() && !app.ui.kalantra.watch_folder_draft.trim().is_empty() {
                    let _ = app.session.execute("kalantra.media.addWatchFolder", json!({"folder": app.ui.kalantra.watch_folder_draft}));
                    app.ui.kalantra.watch_folder_draft.clear();
                }
            });
            for wf in &app.session.project.studio.watch_folders {
                ui.label(RichText::new(format!("• Watching: {wf}")).size(10.5).color(pal::ROYAL_BLUE_BRIGHT));
            }
        });

        ui.add_space(6.0);
        studio_card(ui, "Live Audio / Voiceover Input Monitor", |ui| {
            let recording = app.session.voiceover.recording();
            ui.horizontal(|ui| {
                if gold_button(ui, if recording { "■ Stop Record" } else { "● Record Voiceover" }).clicked() {
                    let _ = crate::panels::voiceover::toggle(app, None);
                }
                if ui.button("Input Settings…").clicked() {
                    let ctx = ui.ctx().clone();
                    let _ = crate::menus::invoke(app, &ctx, "voiceover.settingsDialog", json!({}));
                }
            });
            ui.add_space(4.0);
            // Dual L/R LED dB meter bars + waveform matching Media mockup
            let (meter_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(meter_r, CornerRadius::same(4), pal::OBSIDIAN_BG);
            p.rect_stroke(meter_r, CornerRadius::same(4), Stroke::new(1.0, Color32::from_rgb(38, 43, 54)), egui::StrokeKind::Inside);
            let split_x = meter_r.left() + meter_r.width() * 0.62;
            let playing = app.playback.playing;
            let active_level: f32 = if recording { 0.82 } else if playing { 0.56 } else { 0.0 };
            for (row, (lbl, fill_frac)) in [("L", active_level), ("R", (active_level * 0.94).min(1.0))].into_iter().enumerate() {
                let y = meter_r.top() + 10.0 + row as f32 * 16.0;
                p.text(Pos2::new(meter_r.left() + 8.0, y + 4.0), egui::Align2::LEFT_CENTER, lbl, egui::FontId::proportional(9.5), Color32::LIGHT_GRAY);
                let bar_w = split_x - meter_r.left() - 26.0;
                let segs = 22usize;
                let seg_w = bar_w / segs as f32;
                for s in 0..segs {
                    let t = s as f32 / segs as f32;
                    let col = if t > 0.85 {
                        Color32::from_rgb(230, 80, 80)
                    } else if t > 0.65 {
                        pal::GOLD_BRIGHT
                    } else {
                        Color32::from_rgb(80, 205, 115)
                    };
                    let active = t <= fill_frac;
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(meter_r.left() + 20.0 + s as f32 * seg_w, y), Vec2::new((seg_w - 1.5).max(1.0), 7.0)),
                        CornerRadius::same(1),
                        if active { col } else { Color32::from_rgb(30, 34, 44) },
                    );
                }
            }
            // Right mini waveform preview
            let wf_left = split_x + 6.0;
            let wf_mid = meter_r.center().y;
            let bars = 18usize;
            let bw = ((meter_r.right() - 8.0 - wf_left) / bars as f32).max(2.0);
            for b in 0..bars {
                let amp = (0.22 + 0.68 * (((b as f32) * 1.17).sin().abs())) * (meter_r.height() * 0.36);
                let x = wf_left + b as f32 * bw;
                p.line_segment([Pos2::new(x, wf_mid - amp), Pos2::new(x, wf_mid + amp)], Stroke::new(1.5, pal::GOLD_BRIGHT));
            }
            ui.label(RichText::new(if recording { "● Recording active on audio track" } else { "● Ready for punch-in voiceover capture" }).size(10.5).color(if recording { Color32::LIGHT_RED } else { Color32::from_rgb(100, 220, 140) }));
        });
    });
}
