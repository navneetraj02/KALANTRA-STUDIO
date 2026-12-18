//! Page 15 — Export & Delivery Suite:
//! - Left: Native Kalantra Export & Encoding engine (`crate::panels::export_mode::show`)
//! - Right: Multi-Version Package Builder (16:9 / 9:16 / 1:1 / 4:5), Delivery Queue with Watermarked
//!   Review toggle & SHA-256 checksums, C2PA Provenance Summary, and Automated Technical QC Scanner
//!   with click-to-jump-to-issue playhead navigation.

use egui::{Color32, Rect, RichText, Vec2};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let left_w = (rect.width() * 0.60).clamp(440.0, 960.0);
    let left_rect = Rect::from_min_size(rect.min, Vec2::new(left_w, rect.height()));
    let right_rect = Rect::from_min_max(egui::pos2(left_rect.right(), rect.top()), rect.max);

    let mut ex_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect));
    crate::panels::export_mode::show(app, &mut ex_ui);

    let mut qc_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect.shrink(10.0)));
    egui::ScrollArea::vertical().id_salt("kalantra.export.right").show(&mut qc_ui, |ui| {
        ui.label(RichText::new("15 · Delivery Queue, Multi-Version & QC").strong().size(15.0).color(pal::GOLD_BRIGHT));
        ui.add_space(6.0);

        studio_card(ui, "Multi-Version Pack & Queue", |ui| {
            ui.horizontal_wrapped(|ui| {
                if gold_button(ui, "Run Technical QC").clicked() {
                    match app.session.execute("kalantra.qc.run", json!({})) {
                        Ok(r) => {
                            let passed = r.get("passed").and_then(serde_json::Value::as_bool).unwrap_or(false);
                            app.ui.status = if passed {
                                "Technical QC PASSED".into()
                            } else {
                                "Technical QC flagged issues — inspect report below".into()
                            };
                        }
                        Err(e) => app.ui.status = e.to_string(),
                    }
                }
                if royal_button(ui, "Build 16:9 + 9:16 + 1:1 + 4:5 Pack").clicked() {
                    match app.session.execute("kalantra.export.buildVersions", json!({})) {
                        Ok(r) => {
                            let n = r.get("versions").and_then(serde_json::Value::as_array).map_or(0, Vec::len);
                            app.ui.status = format!("Queued {n} multi-aspect delivery variants (16:9, 9:16, 1:1, 4:5)");
                        }
                        Err(e) => app.ui.status = e.to_string(),
                    }
                }
                if ui.button("9:16 Vertical Cut").clicked() {
                    let _ = app.session.execute(
                        "file.newSequence",
                        json!({"name": "9x16 Vertical Cut", "width": 1080, "height": 1920, "fps": 29.97}),
                    );
                    app.ui.status = "Created 9:16 Vertical Sequence".into();
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut app.ui.kalantra.export_watermarked, "Watermarked Review Copy");
                if royal_button(ui, "Queue H.264 Master").clicked() {
                    match app.session.execute(
                        "kalantra.export.queueJob",
                        json!({
                            "preset": "H.264 Broadcast 4K",
                            "aspect": "16:9",
                            "watermarked": app.ui.kalantra.export_watermarked,
                        }),
                    ) {
                        Ok(r) => {
                            let id = r.get("id").and_then(serde_json::Value::as_u64).unwrap_or(0);
                            app.ui.status = format!("Queued export job #{id}");
                        }
                        Err(e) => app.ui.status = e.to_string(),
                    }
                }
                if ui.button("Queue ProRes 422 HQ").clicked() {
                    let _ = app.session.execute(
                        "kalantra.export.queueJob",
                        json!({
                            "preset": "Apple ProRes 422 HQ",
                            "aspect": "16:9",
                            "watermarked": app.ui.kalantra.export_watermarked,
                        }),
                    );
                    app.ui.status = "Queued ProRes 422 HQ master".into();
                }
            });

            let queue = app.session.project.studio.export_queue.clone();
            if !queue.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("Delivery Queue ({} job(s)):", queue.len())).strong().color(pal::ROYAL_BLUE_BRIGHT));
                for job in queue.iter().rev().take(6) {
                    let wm = if job.watermarked { " · WM" } else { "" };
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "#{} [{}] {} ({}{wm}) · {} · sha:{}",
                                job.id, job.status, job.sequence_name, job.aspect, job.preset, &job.checksum[..job.checksum.len().min(10)]
                            ))
                            .small(),
                        );
                    });
                }
            }
        });
        ui.add_space(8.0);

        studio_card(ui, "Content Credentials (C2PA / AI Provenance)", |ui| {
            let disclosed = app.session.project.studio.gen_jobs.iter().filter(|j| j.ai_disclosed).count();
            let total_gen = app.session.project.studio.gen_jobs.len();
            let watermark_flag = app.ui.kalantra.export_watermarked;
            let encrypted = app.session.project.studio.governance.encrypted_package;
            ui.label(format!(
                "AI Assets Disclosed: {disclosed}/{total_gen} · Encrypted Delivery: {} · Review Watermark: {}",
                if encrypted { "On" } else { "Off" },
                if watermark_flag { "On" } else { "Off" }
            ));
        });
        ui.add_space(8.0);

        studio_card(ui, "Technical QC Reports & Timeline Diagnostics", |ui| {
            let reports = app.session.project.studio.qc_reports.clone();
            if reports.is_empty() {
                ui.label(RichText::new("Run Technical QC to scan black gaps, frozen holds, loudness (EBU R128), caption reading speed, and compute manifest SHA-256.").color(Color32::GRAY));
            }
            for rep in reports.iter().rev().take(5) {
                let badge = if rep.passed { ("PASSED", Color32::from_rgb(130, 230, 150)) } else { ("ISSUES FOUND", Color32::from_rgb(255, 130, 130)) };
                egui::Frame::new()
                    .fill(pal::OBSIDIAN_BG)
                    .stroke(egui::Stroke::new(1.0, pal::BORDER_ROYAL))
                    .corner_radius(6.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Report #{} · {}", rep.id, rep.sequence_name)).strong().color(Color32::WHITE));
                            ui.label(RichText::new(badge.0).strong().color(badge.1));
                        });
                        ui.label(RichText::new(format!("LUFS: {:.1} · True Peak: {:.1} dBTP · SHA-256: {}…", rep.integrated_lufs, rep.true_peak_db, &rep.sha256[..rep.sha256.len().min(16)])).small().color(pal::ROYAL_BLUE_BRIGHT));
                        ui.label(format!("Black Gaps: {} · Static Holds: {} · Caption QC: {}", rep.black_frames, rep.frozen_frames, rep.caption_issues));
                        for iss in &rep.issues {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("[{}] {}", iss.severity, iss.message)).small().color(Color32::from_rgb(255, 210, 120)));
                                if ui.small_button("Jump").clicked() {
                                    let _ = app.session.execute("playhead.set", json!({"time": iss.time_ticks}));
                                }
                            });
                        }
                    });
                ui.add_space(4.0);
            }
        });
    });
}
