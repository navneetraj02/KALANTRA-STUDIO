//! Page 02 — Project Setup & Management: authoritative project settings, format/color/audio
//! configuration, metadata & naming conventions, autosave/recovery, version history snapshots,
//! revision comparison, branching, workspace layouts, and project verification/packaging.

use egui::{Color32, Rect, RichText, Stroke, Vec2};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(16.0, 12.0))));
    child.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("02 · Project Setup & Management").strong().size(18.0).color(pal::GOLD_BRIGHT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if gold_button(ui, "Save Snapshot").clicked() {
                    let label = app.ui.kalantra.snapshot_label.clone();
                    let branch = app.ui.kalantra.project_branch_draft.clone();
                    let notes = app.ui.kalantra.snapshot_notes.clone();
                    match app.session.execute("kalantra.snapshot.create", json!({"label": label, "branch": branch, "notes": notes})) {
                        Ok(_) => app.ui.status = "Project snapshot saved".into(),
                        Err(e) => app.ui.status = e.to_string(),
                    }
                }
                if royal_button(ui, "Save Project").clicked() {
                    let ctx = ui.ctx().clone();
                    let _ = crate::menus::invoke(app, &ctx, "file.save", json!({}));
                }
                if ui.button("Verify Project Health").clicked()
                    && let Ok(r) = app.session.execute("kalantra.project.verify", json!({}))
                {
                    let healthy = r.get("healthy").and_then(serde_json::Value::as_bool).unwrap_or(false);
                    let media = r.get("mediaCount").and_then(serde_json::Value::as_u64).unwrap_or(0);
                    let off = r.get("offlineMedia").and_then(serde_json::Value::as_u64).unwrap_or(0);
                    app.ui.status = format!("Project health: {} ({media} media, {off} offline)", if healthy { "PASS" } else { "NEEDS RELINK" });
                }
            });
        });
        ui.add_space(8.0);

        if app.ui.kalantra.project_name_draft.is_empty() {
            app.ui.kalantra.project_name_draft = app.session.project.name.clone();
        }
        let seq_info = app.session.active_sequence().map(|s| (s.settings.width, s.settings.height, s.settings.frame_rate.as_f64(), s.settings.sample_rate));

        egui::ScrollArea::vertical().id_salt("kalantra.project.scroll").show(ui, |ui| {
            ui.columns(2, |cols| {
                studio_card(&mut cols[0], "Project & Timeline Format", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Project Name:");
                        ui.text_edit_singleline(&mut app.ui.kalantra.project_name_draft);
                    });
                    if let Some((w, h, fps, sr)) = seq_info {
                        ui.label(RichText::new(format!("Active Sequence: {w}×{h} @ {fps:.3} fps · Audio {sr} Hz")).color(pal::ROYAL_BLUE_BRIGHT));
                    } else {
                        ui.label(RichText::new("No active sequence yet").color(Color32::GRAY));
                    }
                    ui.add_space(4.0);
                    ui.label("Quick Resolution & Frame Rate Presets:");
                    ui.horizontal_wrapped(|ui| {
                        for (label, w, h, fps) in [
                            ("4K UHD 24", 3840u32, 2160u32, 24.0),
                            ("1080p 23.976", 1920, 1080, 23.976),
                            ("1080p 60", 1920, 1080, 60.0),
                            ("9:16 Vertical 30", 1080, 1920, 30.0),
                            ("2.39:1 Scope", 1920, 804, 24.0),
                        ] {
                            if ui.button(label).clicked() {
                                let name = app.ui.kalantra.project_name_draft.clone();
                                let _ = app.session.execute("kalantra.project.configure", json!({"name": name, "width": w, "height": h, "fps": fps}));
                                app.ui.status = format!("Applied {label} ({w}x{h} @ {fps} fps)");
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Audio Sample Rate:");
                        for sr in [44100u32, 48000, 96000] {
                            if ui.button(format!("{sr} Hz")).clicked() {
                                let _ = app.session.execute("kalantra.project.configure", json!({"sampleRate": sr}));
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if royal_button(ui, "Apply Project Name").clicked() {
                            let name = app.ui.kalantra.project_name_draft.clone();
                            let _ = app.session.execute("kalantra.project.configure", json!({"name": name}));
                        }
                        if ui.button("Sequence Settings…").clicked() {
                            crate::panels::sequence_settings::open(app, ui.ctx());
                        }
                        if ui.button("Project Manager…").clicked() {
                            let ctx = ui.ctx().clone();
                            let _ = crate::menus::invoke(app, &ctx, "file.projectManager", json!({}));
                        }
                    });
                });

                cols[0].add_space(8.0);
                studio_card(&mut cols[0], "Production Metadata & Naming Rules", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Director:");
                        ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.meta_director).desired_width(130.0));
                        ui.label("Client:");
                        ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.meta_client).desired_width(130.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Code:");
                        ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.meta_code).desired_width(90.0));
                        ui.label("Reel Prefix:");
                        ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.meta_reel_prefix).desired_width(70.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Naming Pattern:");
                        ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.meta_naming).desired_width(180.0));
                        if royal_button(ui, "Save Metadata").clicked() {
                            let _ = app.session.execute(
                                "kalantra.project.setMetadata",
                                json!({
                                    "director": app.ui.kalantra.meta_director,
                                    "client": app.ui.kalantra.meta_client,
                                    "productionCode": app.ui.kalantra.meta_code,
                                    "reelPrefix": app.ui.kalantra.meta_reel_prefix,
                                    "namingPattern": app.ui.kalantra.meta_naming,
                                }),
                            );
                            app.ui.status = "Saved project production metadata".into();
                        }
                    });
                });

                cols[0].add_space(8.0);
                studio_card(&mut cols[0], "Color Management, Layouts & Interchange Packaging", |ui| {
                    let spaces = [("Rec. 709", "Rec709"), ("Rec. 2020 HLG", "Rec2020Hlg"), ("Rec. 2020 PQ", "Rec2020Pq")];
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Working Color Space:");
                        for (label, id) in spaces {
                            if ui.button(label).clicked() {
                                let _ = app.session.execute("sequence.setWorkingColorSpace", json!({"colorSpace": id}));
                                app.ui.status = format!("Working color space set to {label}");
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Save Workspace Layout").clicked() {
                            let ctx = ui.ctx().clone();
                            let _ = crate::menus::invoke(app, &ctx, "window.workspace.saveChanges", json!({}));
                        }
                        if ui.button("Reset Workspace Layout").clicked() {
                            let ctx = ui.ctx().clone();
                            let _ = crate::menus::invoke(app, &ctx, "window.workspace.reset", json!({}));
                        }
                        if ui.button("Export Selection Project…").clicked() {
                            let ctx = ui.ctx().clone();
                            let _ = crate::menus::invoke(app, &ctx, "file.exportSelectionProject", json!({}));
                        }
                        if ui.button("Export EDL…").clicked() {
                            let ctx = ui.ctx().clone();
                            let _ = crate::menus::invoke(app, &ctx, "file.exportEdl", json!({}));
                        }
                        if ui.button("Export FCPXML…").clicked() {
                            let ctx = ui.ctx().clone();
                            let _ = crate::menus::invoke(app, &ctx, "file.exportFcpxml", json!({}));
                        }
                        if ui.button("Export OTIO…").clicked() {
                            let ctx = ui.ctx().clone();
                            let _ = crate::menus::invoke(app, &ctx, "file.exportOtio", json!({}));
                        }
                    });
                });

                studio_card(&mut cols[1], "Version History, Snapshots, Compare & Branching", |ui| {
                    let branch = if app.session.project.studio.active_branch.is_empty() {
                        "main"
                    } else {
                        &app.session.project.studio.active_branch
                    };
                    ui.label(RichText::new(format!("Active Branch: {branch} · Autosave every {} min", app.session.prefs.auto_save.interval_minutes)).strong().color(pal::ROYAL_BLUE_BRIGHT));
                    ui.horizontal(|ui| {
                        ui.label("Snapshot Label:");
                        ui.text_edit_singleline(&mut app.ui.kalantra.snapshot_label);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Branch:");
                        ui.text_edit_singleline(&mut app.ui.kalantra.project_branch_draft);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Notes:");
                        ui.text_edit_singleline(&mut app.ui.kalantra.snapshot_notes);
                    });
                    if !app.ui.kalantra.compare_result.is_empty() {
                        ui.label(RichText::new(&app.ui.kalantra.compare_result).color(pal::GOLD_BRIGHT));
                    }
                    ui.add_space(6.0);
                    let revisions = app.session.project.studio.revisions.clone();
                    if revisions.is_empty() {
                        ui.label(RichText::new("No snapshots yet. Click 'Save Snapshot' to create a restore point or branch.").color(Color32::GRAY));
                    } else {
                        for rev in revisions.iter().rev() {
                            egui::Frame::new()
                                .fill(pal::CHROME_BLACK)
                                .stroke(Stroke::new(1.0, pal::BORDER_ROYAL))
                                .inner_margin(egui::Margin::same(6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(format!("#{} · {} [{}]", rev.id, rev.label, rev.branch)).strong().color(pal::GOLD_BRIGHT));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if royal_button(ui, "Restore").clicked() {
                                                match app.session.execute("kalantra.snapshot.restore", json!({"id": rev.id})) {
                                                    Ok(_) => app.ui.status = format!("Restored snapshot #{}", rev.id),
                                                    Err(e) => app.ui.status = e.to_string(),
                                                }
                                            }
                                            if ui.button("Branch").clicked() {
                                                let bname = format!("{}-alt-{}", rev.branch, rev.id);
                                                let _ = app.session.execute("kalantra.snapshot.create", json!({"label": format!("Branch from #{}", rev.id), "branch": bname}));
                                            }
                                            if ui.button("Compare").clicked()
                                                && let Ok(diff) = app.session.execute("kalantra.snapshot.compare", json!({"a": rev.id}))
                                            {
                                                let ds = diff.get("deltaSequences").and_then(serde_json::Value::as_i64).unwrap_or(0);
                                                let dc = diff.get("deltaClips").and_then(serde_json::Value::as_i64).unwrap_or(0);
                                                app.ui.kalantra.compare_result = format!("Diff vs #{}: {ds:+} sequence(s), {dc:+} clip(s)", rev.id);
                                            }
                                        });
                                    });
                                    ui.label(RichText::new(format!("{} sequences · {} clips · {}", rev.sequence_count, rev.clip_count, rev.notes)).size(11.0).color(Color32::LIGHT_GRAY));
                                });
                            ui.add_space(4.0);
                        }
                    }
                });
            });
        });
    });
}
