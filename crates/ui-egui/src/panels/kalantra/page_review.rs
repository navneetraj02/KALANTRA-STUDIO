//! Page 04 — Source Viewer, Review & Collaboration: synchronized Source & Program comparison,
//! interactive frame visual annotations, time-range & frame-accurate comments, replies, task
//! conversion, cut approvals, and collaborator role/download permissions.

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Stroke, Vec2};
use filmcraft_time::{TimeDisplay, format_time};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let top_h = 38.0;
    let top_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_h));
    let body_rect = Rect::from_min_max(egui::pos2(rect.left(), top_rect.bottom()), rect.max);

    ui.painter().rect_filled(top_rect, CornerRadius::ZERO, pal::CHROME_BLACK);
    let mut top_ui = ui.new_child(egui::UiBuilder::new().max_rect(top_rect.shrink2(Vec2::new(12.0, 5.0))));
    top_ui.horizontal_centered(|ui| {
        ui.label(RichText::new("04 · Source Viewer, Review & Collaboration").strong().size(14.5).color(pal::GOLD_BRIGHT));
        ui.separator();
        ui.label("Compare:");
        for mode in ["Side-by-Side", "Split Wipe", "Difference"] {
            let active = app.ui.kalantra.review_compare_mode == mode;
            if ui.selectable_label(active, mode).clicked() {
                app.ui.kalantra.review_compare_mode = mode.into();
                let cmd = if mode == "Side-by-Side" { "view.display.composite" } else { "view.display.comparison" };
                let ctx = ui.ctx().clone();
                let _ = crate::menus::invoke(app, &ctx, cmd, json!({}));
            }
        }
        if app.ui.kalantra.review_compare_mode == "Split Wipe" {
            ui.add(egui::Slider::new(&mut app.ui.kalantra.review_wipe, 0.0..=1.0).show_value(false));
        }
        ui.separator();
        if royal_button(ui, "Mark In (I)").clicked() {
            let _ = app.session.execute("markers.markIn", json!({"target": "source"}));
        }
        if royal_button(ui, "Mark Out (O)").clicked() {
            let _ = app.session.execute("markers.markOut", json!({"target": "source"}));
        }
        if ui.button("Make Subclip").clicked() {
            let _ = app.session.execute("clip.makeSubclip", json!({}));
        }
    });

    let right_w = (body_rect.width() * 0.34).clamp(310.0, 450.0);
    let viewers_rect = Rect::from_min_size(body_rect.min, Vec2::new(body_rect.width() - right_w, body_rect.height()));
    let sidebar_rect = Rect::from_min_max(egui::pos2(viewers_rect.right(), body_rect.top()), body_rect.max);

    let half_w = viewers_rect.width() * 0.5;
    let src_rect = Rect::from_min_size(viewers_rect.min, Vec2::new(half_w, viewers_rect.height()));
    let prg_rect = Rect::from_min_max(egui::pos2(src_rect.right(), viewers_rect.top()), viewers_rect.max);

    crate::panels::monitor::show(app, ui, src_rect, crate::panels::monitor::Which::Source);
    crate::panels::monitor::show(app, ui, prg_rect, crate::panels::monitor::Which::Program);

    // Paint visual review annotations near the active playhead over the Program monitor
    let cur_ticks = app.session.playhead().0;
    let painter = ui.painter_at(prg_rect);
    if app.ui.kalantra.review_compare_mode == "Split Wipe" {
        let wx = prg_rect.left() + prg_rect.width() * app.ui.kalantra.review_wipe;
        painter.line_segment([Pos2::new(wx, prg_rect.top() + 28.0), Pos2::new(wx, prg_rect.bottom() - 40.0)], Stroke::new(2.0, pal::GOLD_BRIGHT));
    }
    for c in &app.session.project.studio.review_comments {
        let near = (c.time_ticks - cur_ticks).abs() < 254_016_000_000 / 2
            || c.end_ticks.is_some_and(|e| cur_ticks >= c.time_ticks && cur_ticks <= e);
        if near && let Some(ann) = &c.annotation {
            let p = Pos2::new(prg_rect.left() + ann.x * prg_rect.width(), prg_rect.top() + ann.y * prg_rect.height());
            match ann.shape.as_str() {
                "rect" => painter.rect_stroke(Rect::from_center_size(p, Vec2::new(90.0, 60.0)), CornerRadius::same(3), Stroke::new(2.0, pal::GOLD_BRIGHT), egui::StrokeKind::Outside),
                "circle" => painter.circle_stroke(p, 36.0, Stroke::new(2.0, pal::GOLD_BRIGHT)),
                "arrow" => {
                    painter.line_segment([p - Vec2::new(28.0, 28.0), p], Stroke::new(2.5, pal::GOLD_BRIGHT));
                    painter.circle_filled(p, 4.0, pal::GOLD_BRIGHT)
                }
                _ => painter.circle_filled(p, 7.0, pal::GOLD_BRIGHT),
            };
            painter.text(p + Vec2::new(10.0, -10.0), egui::Align2::LEFT_BOTTOM, &c.author, egui::FontId::proportional(11.0), pal::GOLD_BRIGHT);
        }
    }

    let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(sidebar_rect.shrink(8.0)));
    egui::ScrollArea::vertical().id_salt("kalantra.review.side").show(&mut side_ui, |ui| {
        studio_card(ui, "Cut Approvals & Sign-Off", |ui| {
            for stage in ["Rough Cut", "Fine Cut", "Final Master"] {
                let current = app
                    .session
                    .project
                    .studio
                    .review_approvals
                    .iter()
                    .find(|a| a.stage == stage)
                    .map_or("Pending", |a| a.status.as_str())
                    .to_string();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(stage).strong());
                    ui.label(RichText::new(&current).color(if current == "Approved" { pal::GOLD_BRIGHT } else { pal::ROYAL_BLUE_BRIGHT }));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Reject").clicked() {
                            let _ = app.session.execute("kalantra.review.approve", json!({"stage": stage, "status": "Changes Requested"}));
                        }
                        if ui.small_button("Approve").clicked() {
                            let _ = app.session.execute("kalantra.review.approve", json!({"stage": stage, "status": "Approved"}));
                        }
                    });
                });
            }
        });
        ui.add_space(6.0);
        studio_card(ui, "Add Frame / Range Review Note", |ui| {
            let rate = app.session.active_sequence().map(|q| q.settings.frame_rate).unwrap_or_default();
            let tc = format_time(app.session.playhead(), rate, false, TimeDisplay::Timecode, 0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("At {tc}")).color(pal::ROYAL_BLUE_BRIGHT));
                ui.checkbox(&mut app.ui.kalantra.review_range_mode, "+2s Range");
            });
            ui.horizontal(|ui| {
                ui.label("Author:");
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.review_author).desired_width(95.0));
                ui.label("Markup:");
                egui::ComboBox::from_id_salt("review.shape").selected_text(&app.ui.kalantra.review_shape).show_ui(ui, |ui| {
                    for s in ["pin", "arrow", "rect", "circle"] {
                        ui.selectable_value(&mut app.ui.kalantra.review_shape, s.into(), s);
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label("Pos X/Y:");
                ui.add(egui::Slider::new(&mut app.ui.kalantra.review_ann_x, 0.1..=0.9).show_value(false));
                ui.add(egui::Slider::new(&mut app.ui.kalantra.review_ann_y, 0.1..=0.9).show_value(false));
            });
            ui.add(egui::TextEdit::multiline(&mut app.ui.kalantra.review_comment_text).desired_rows(2).desired_width(f32::INFINITY).hint_text("Enter review note…"));
            ui.horizontal(|ui| {
                if gold_button(ui, "Post Comment").clicked() && !app.ui.kalantra.review_comment_text.trim().is_empty() {
                    let end = app.ui.kalantra.review_range_mode.then_some(cur_ticks + 2 * 254_016_000_000);
                    let _ = app.session.execute(
                        "kalantra.review.comment",
                        json!({
                            "text": app.ui.kalantra.review_comment_text,
                            "author": app.ui.kalantra.review_author,
                            "shape": app.ui.kalantra.review_shape,
                            "x": app.ui.kalantra.review_ann_x,
                            "y": app.ui.kalantra.review_ann_y,
                            "end": end,
                        }),
                    );
                    app.ui.kalantra.review_comment_text.clear();
                }
                if ui.button("Export CSV").clicked() {
                    let ctx = ui.ctx().clone();
                    let _ = crate::menus::invoke(app, &ctx, "markers.exportCsv", json!({}));
                }
            });
        });
        ui.add_space(6.0);
        studio_card(ui, "Review Comments Thread", |ui| {
            let comments = app.session.project.studio.review_comments.clone();
            let rate = app.session.active_sequence().map(|q| q.settings.frame_rate).unwrap_or_default();
            if comments.is_empty() {
                ui.label(RichText::new("No review comments yet.").color(Color32::GRAY));
            }
            for c in comments.iter().rev() {
                let tc = format_time(filmcraft_time::Tick(c.time_ticks), rate, false, TimeDisplay::Timecode, 0);
                egui::Frame::new()
                    .fill(pal::CHROME_BLACK)
                    .stroke(Stroke::new(1.0, if c.resolved { Color32::DARK_GRAY } else { pal::ROYAL_BLUE }))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button(&tc).clicked() {
                                let _ = app.session.execute("playhead.set", json!({"time": c.time_ticks}));
                            }
                            ui.label(RichText::new(&c.author).strong().color(pal::GOLD_BRIGHT));
                            if c.resolved {
                                ui.label(RichText::new("RESOLVED").size(10.0).color(Color32::LIGHT_GREEN));
                            }
                        });
                        ui.label(&c.text);
                        for r in &c.replies {
                            ui.label(RichText::new(format!("  ↳ {}: {}", r.author, r.text)).size(11.0).color(Color32::LIGHT_GRAY));
                        }
                        ui.horizontal(|ui| {
                            if ui.small_button(if c.resolved { "Reopen" } else { "Resolve" }).clicked() {
                                let _ = app.session.execute("kalantra.review.resolve", json!({"id": c.id}));
                            }
                            if !c.task_created && ui.small_button("→ Task Marker").clicked() {
                                let _ = app.session.execute("kalantra.review.toTask", json!({"id": c.id}));
                            }
                            if ui.small_button("Reply").clicked() {
                                app.ui.kalantra.review_reply_target = Some(c.id);
                            }
                        });
                        if app.ui.kalantra.review_reply_target == Some(c.id) {
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.review_reply_draft).desired_width(140.0));
                                if ui.small_button("Send").clicked() && !app.ui.kalantra.review_reply_draft.trim().is_empty() {
                                    let _ = app.session.execute("kalantra.review.reply", json!({"id": c.id, "text": app.ui.kalantra.review_reply_draft}));
                                    app.ui.kalantra.review_reply_draft.clear();
                                    app.ui.kalantra.review_reply_target = None;
                                }
                            });
                        }
                    });
                ui.add_space(4.0);
            }
        });
        ui.add_space(6.0);
        studio_card(ui, "Team Roles & Download Permissions", |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.collab_name).hint_text("Collaborator…").desired_width(105.0));
                egui::ComboBox::from_id_salt("collab.role").selected_text(&app.ui.kalantra.collab_role).width(85.0).show_ui(ui, |ui| {
                    for r in ["Editor", "Colorist", "Reviewer", "Client"] {
                        ui.selectable_value(&mut app.ui.kalantra.collab_role, r.into(), r);
                    }
                });
                if royal_button(ui, "Grant").clicked() && !app.ui.kalantra.collab_name.trim().is_empty() {
                    let _ = app.session.execute(
                        "kalantra.review.setRole",
                        json!({"name": app.ui.kalantra.collab_name, "role": app.ui.kalantra.collab_role, "canDownload": app.ui.kalantra.collab_download}),
                    );
                    app.ui.kalantra.collab_name.clear();
                }
            });
            ui.checkbox(&mut app.ui.kalantra.collab_download, "Allow review file download");
            for col in &app.session.project.studio.collaborators {
                ui.label(RichText::new(format!("• {} — {} ({})", col.name, col.role, if col.can_download { "Download OK" } else { "Stream Only" })).size(11.0));
            }
        });
    });
}
