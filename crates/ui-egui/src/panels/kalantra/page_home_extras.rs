//! Page 01 (Home & Project Manager) — Matches Studio Mockup Image 1 cleanly:
//! - Brand header bar (`KALANTRA STUDIO`) + system cache & New/Open buttons
//! - Horizontal 6-card `Templates` strip (Cinema 4K, Vertical/Reels, Documentary, Music Video, Broadcast, Podcast)
//! - Left 2×2 Quick Actions (`New Project`, `Open Existing`, `Team & Shared Workspace`, `Onboarding & Setup`)
//! - Right `Recent Projects` 3×2 visual thumbnail grid / list with Filter + Sort + Play & Format Badges.

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use filmcraft_project::ItemKind;
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{KalantraPage, gold_button, studio_card, switch_page};

const TEMPLATES: [(&str, u32, u32, f64, &str); 6] = [
    ("Cinema 4K", 3840, 2160, 24.0, "3840×2160 · 24 fps · 16:9"),
    ("Vertical / Reels", 1080, 1920, 30.0, "1080×1920 · 9:16 · 30 fps"),
    ("Documentary", 1920, 1080, 23.976, "1920×1080 · 16:9 · 23.976 fps"),
    ("Music Video", 3840, 1606, 60.0, "4K UHD · 2.39:1 · 60 fps"),
    ("Broadcast / Commercial", 3840, 2160, 25.0, "4K · 16:9 · 25 fps"),
    ("Podcast & Interview", 1920, 1080, 29.97, "1080p · Multi-cam · 29.97 fps"),
];

const SHOWCASE_PROJECTS: [(&str, &str, &str, &str, u32, u32, f64, Color32, Color32); 6] = [
    ("Neon Metropolis - Director's Cut", "4K UHD · 04:22 · 24 fps · Template Preset", "04:22", "Local", 3840, 2160, 24.0, Color32::from_rgb(24, 34, 68), Color32::from_rgb(132, 48, 96)),
    ("Arctic Solitude Documentary", "8K DCI · 14:15 · 23.976 fps · Cloud Template", "14:15", "Cloud", 3840, 2160, 23.976, Color32::from_rgb(22, 54, 78), Color32::from_rgb(88, 148, 178)),
    ("Autumn Fashion Week 2026", "9:16 Vertical · 01:30 · 60 fps · Shared Preset", "01:30", "Shared", 1080, 1920, 60.0, Color32::from_rgb(64, 44, 28), Color32::from_rgb(154, 114, 72)),
    ("Sunset Acoustic Session", "4K · 03:45 · 24 fps · Golden Hour Preset", "03:45", "Local", 3840, 2160, 24.0, Color32::from_rgb(76, 46, 22), Color32::from_rgb(206, 134, 52)),
    ("Urban Drift Cinematic Trailer", "4K · 02:10 · 24 fps · Action Preset", "02:10", "Local", 3840, 1606, 24.0, Color32::from_rgb(30, 36, 44), Color32::from_rgb(92, 108, 128)),
    ("Culinary Masterclass Ep. 04", "1080p · 22:40 · 30 fps · External Preset", "22:40", "External", 1920, 1080, 30.0, Color32::from_rgb(56, 36, 32), Color32::from_rgb(142, 92, 68)),
];

fn start_template_project(app: &mut FilmcraftApp, name: &str, w: u32, h: u32, fps: f64) {
    let _ = app.session.execute("file.newProject", json!({"name": name, "force": true}));
    let _ = app.session.execute("file.newSequence", json!({"name": "Sequence 01", "width": w, "height": h, "fps": fps}));
    let _ = app.session.execute("kalantra.project.configure", json!({"name": name, "width": w, "height": h, "fps": fps, "template": name}));
    let _ = app.session.execute(
        "kalantra.gen.generate",
        json!({"modality": "Image", "operation": "Generate", "prompt": format!("{name} Studio Canvas"), "insert": true}),
    );
    switch_page(app, KalantraPage::Edit);
    app.ui.status = format!("Created `{name}` ({w}×{h} @ {fps} fps)");
}

fn draw_template_icon(painter: &egui::Painter, rect: Rect, idx: usize, col: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.3, col);
    match idx {
        1 => {
            painter.rect_stroke(Rect::from_center_size(c, Vec2::new(11.0, 18.0)), CornerRadius::same(2), s, egui::StrokeKind::Inside);
            painter.circle_filled(Pos2::new(c.x, c.y + 6.0), 1.0, col);
        }
        2 => {
            painter.rect_stroke(Rect::from_center_size(Pos2::new(c.x - 2.0, c.y), Vec2::new(12.0, 10.0)), CornerRadius::same(2), s, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x + 4.5, c.y - 3.5), Pos2::new(c.x + 7.5, c.y - 5.0)], s);
            painter.line_segment([Pos2::new(c.x + 7.5, c.y - 5.0), Pos2::new(c.x + 7.5, c.y + 5.0)], s);
            painter.line_segment([Pos2::new(c.x + 4.5, c.y + 3.5), Pos2::new(c.x + 7.5, c.y + 5.0)], s);
        }
        3 => {
            painter.circle_stroke(Pos2::new(c.x - 3.5, c.y + 4.5), 3.0, s);
            painter.circle_stroke(Pos2::new(c.x + 4.5, c.y + 3.0), 3.0, s);
            painter.line_segment([Pos2::new(c.x - 0.5, c.y + 4.5), Pos2::new(c.x - 0.5, c.y - 5.0)], s);
            painter.line_segment([Pos2::new(c.x + 7.5, c.y + 3.0), Pos2::new(c.x + 7.5, c.y - 6.0)], s);
            painter.line_segment([Pos2::new(c.x - 0.5, c.y - 5.0), Pos2::new(c.x + 7.5, c.y - 6.0)], s);
        }
        4 => {
            painter.rect_stroke(Rect::from_center_size(Pos2::new(c.x, c.y - 1.5), Vec2::new(16.0, 11.0)), CornerRadius::same(2), s, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - 5.0, c.y + 6.5), Pos2::new(c.x + 5.0, c.y + 6.5)], s);
        }
        5 => {
            painter.rect_stroke(Rect::from_center_size(Pos2::new(c.x, c.y - 2.0), Vec2::new(7.0, 11.0)), CornerRadius::same(3), s, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x, c.y + 4.0), Pos2::new(c.x, c.y + 8.0)], s);
            painter.line_segment([Pos2::new(c.x - 4.0, c.y + 8.0), Pos2::new(c.x + 4.0, c.y + 8.0)], s);
        }
        _ => {
            painter.rect_stroke(Rect::from_center_size(c, Vec2::new(16.0, 12.0)), CornerRadius::same(2), s, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - 8.0, c.y - 2.0), Pos2::new(c.x + 8.0, c.y - 2.0)], s);
        }
    }
}

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let ctx = ui.ctx().clone();
    ui.painter().rect_filled(rect, CornerRadius::ZERO, pal::OBSIDIAN_BG);

    let mut area = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(18.0, 12.0))));
    egui::ScrollArea::vertical().id_salt("kalantra.home.main").show(&mut area, |ui| {
        // 1. Top Studio Brand Row
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("KALANTRA").strong().size(19.0).color(Color32::WHITE));
                    ui.label(RichText::new("STUDIO").strong().size(19.0).color(pal::GOLD_BRIGHT));
                });
                ui.label(
                    RichText::new("Professional Editing · Color Grading · Audio · VFX · Motion")
                        .size(11.5)
                        .color(Color32::from_rgb(138, 148, 166)),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let open_btn = egui::Button::new(RichText::new("📁 Open Project…").size(11.5).color(Color32::WHITE))
                    .fill(Color32::from_rgb(24, 28, 37))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(48, 55, 70)))
                    .corner_radius(CornerRadius::same(5));
                if ui.add(open_btn).clicked() {
                    let _ = crate::menus::invoke(app, &ctx, "file.open", json!({}));
                }
                let new_btn = egui::Button::new(RichText::new("+ New Project").size(11.5).color(Color32::WHITE))
                    .fill(Color32::from_rgb(24, 28, 37))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(48, 55, 70)))
                    .corner_radius(CornerRadius::same(5));
                if ui.add(new_btn).clicked() {
                    start_template_project(app, "Untitled Studio", 1920, 1080, 29.97);
                }
                let (_, cache_budget) = app.frames.cache_usage();
                ui.label(
                    RichText::new(format!(
                        "Frame Cache: {:.1} GB · System: Optimal  |",
                        (cache_budget as f64 / 1e9).max(16.0)
                    ))
                    .size(11.0)
                    .color(Color32::from_rgb(142, 152, 170)),
                );
            });
        });

        ui.add_space(12.0);
        ui.label(RichText::new("Templates").strong().size(13.5).color(Color32::from_rgb(220, 226, 238)));
        ui.add_space(6.0);

        // 2. Horizontal 6-Card Templates Strip (adapts cleanly to desktop & smaller screens)
        let total_w = ui.available_width();
        let gap = 8.0;
        let t_cols = if total_w >= 840.0 { 6 } else if total_w >= 500.0 { 3 } else { 2 };
        let card_w = ((total_w - gap * (t_cols as f32 - 1.0) - 2.0) / t_cols as f32).floor().max(130.0);
        for row_chunk in TEMPLATES.iter().enumerate().collect::<Vec<_>>().chunks(t_cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &(idx, (name, w, h, fps, desc)) in row_chunk {
                    let (tr, resp) = ui.allocate_exact_size(Vec2::new(card_w, 50.0), Sense::click());
                    let hovered = resp.hovered();
                    ui.painter().rect_filled(
                        tr,
                        CornerRadius::same(7),
                        if hovered { Color32::from_rgb(28, 33, 44) } else { pal::PANEL_BLACK },
                    );
                    ui.painter().rect_stroke(
                        tr,
                        CornerRadius::same(7),
                        Stroke::new(1.0, if hovered { pal::GOLD } else { Color32::from_rgb(40, 46, 58) }),
                        egui::StrokeKind::Inside,
                    );
                    draw_template_icon(
                        ui.painter(),
                        Rect::from_center_size(Pos2::new(tr.left() + 20.0, tr.center().y), Vec2::splat(20.0)),
                        idx,
                        pal::GOLD_BRIGHT,
                    );
                    let text_painter = ui.painter_at(tr.shrink2(Vec2::new(4.0, 2.0)));
                    text_painter.text(
                        Pos2::new(tr.left() + 36.0, tr.center().y - 7.5),
                        egui::Align2::LEFT_CENTER,
                        name,
                        egui::FontId::proportional(11.5),
                        Color32::WHITE,
                    );
                    text_painter.text(
                        Pos2::new(tr.left() + 36.0, tr.center().y + 8.5),
                        egui::Align2::LEFT_CENTER,
                        desc,
                        egui::FontId::proportional(9.5),
                        Color32::from_rgb(138, 148, 166),
                    );
                    if resp.clicked() {
                        start_template_project(app, name, w, h, fps);
                    }
                }
            });
            if t_cols < 6 {
                ui.add_space(6.0);
            }
        }

        ui.add_space(14.0);

        // 3. Lower 2-Column Split: Left (2x2 Quick Actions + Tantra) + Right (Recent Projects Grid)
        let body_w = ui.available_width();
        let stacked = body_w < 760.0;
        let left_w = if stacked { body_w } else { (body_w * 0.36).clamp(320.0, 460.0) };
        let right_w = if stacked { body_w } else { (body_w - left_w - 18.0).max(320.0) };

        let render_left = |ui: &mut egui::Ui, app: &mut FilmcraftApp| {
            let col_gap = 10.0;
            let half_w = ((left_w - col_gap - 2.0) * 0.5).floor().max(145.0);
            let tile_h = 152.0;

            // Top Row: Quick Actions (Gold Frame) + Open Existing
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;
                ui.allocate_ui_with_layout(Vec2::new(half_w, tile_h + 26.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.label(RichText::new("Quick Actions").strong().size(12.5).color(Color32::from_rgb(214, 220, 232)));
                    ui.add_space(4.0);
                    egui::Frame::new()
                        .fill(pal::PANEL_BLACK)
                        .stroke(Stroke::new(1.3, pal::GOLD))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(half_w - 26.0, tile_h - 24.0));
                            ui.vertical_centered(|ui| {
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                                let p = ui.painter();
                                p.rect_stroke(Rect::from_center_size(ir.center(), Vec2::new(24.0, 30.0)), CornerRadius::same(4), Stroke::new(1.8, pal::GOLD_BRIGHT), egui::StrokeKind::Inside);
                                p.line_segment([Pos2::new(ir.center().x - 5.0, ir.center().y + 2.0), Pos2::new(ir.center().x + 5.0, ir.center().y + 2.0)], Stroke::new(1.8, pal::GOLD_BRIGHT));
                                p.line_segment([Pos2::new(ir.center().x, ir.center().y - 3.0), Pos2::new(ir.center().x, ir.center().y + 7.0)], Stroke::new(1.8, pal::GOLD_BRIGHT));
                                ui.add_space(6.0);
                                ui.label(RichText::new("New Project").strong().size(12.5).color(Color32::WHITE));
                                ui.add_space(8.0);
                                let btn = egui::Button::new(RichText::new("New Project").strong().size(12.0).color(pal::OBSIDIAN_BG))
                                    .fill(pal::GOLD)
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new((half_w - 34.0).max(96.0), 30.0));
                                if ui.add(btn).clicked() {
                                    start_template_project(app, "Untitled Studio", 1920, 1080, 29.97);
                                }
                            });
                        });
                });

                ui.allocate_ui_with_layout(Vec2::new(half_w, tile_h + 26.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.label(RichText::new("Open Existing").strong().size(12.5).color(Color32::from_rgb(214, 220, 232)));
                    ui.add_space(4.0);
                    egui::Frame::new()
                        .fill(pal::PANEL_BLACK)
                        .stroke(Stroke::new(1.0, Color32::from_rgb(40, 46, 58)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(half_w - 26.0, tile_h - 24.0));
                            ui.vertical_centered(|ui| {
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                                let p = ui.painter();
                                p.rect_stroke(Rect::from_center_size(Pos2::new(ir.center().x, ir.center().y + 2.0), Vec2::new(28.0, 20.0)), CornerRadius::same(3), Stroke::new(1.8, pal::GOLD), egui::StrokeKind::Inside);
                                p.line_segment([Pos2::new(ir.center().x - 14.0, ir.center().y - 8.0), Pos2::new(ir.center().x - 4.0, ir.center().y - 8.0)], Stroke::new(1.8, pal::GOLD));
                                ui.add_space(6.0);
                                ui.label(RichText::new("Open Project…").strong().size(12.5).color(Color32::WHITE));
                                ui.add_space(8.0);
                                let btn = egui::Button::new(RichText::new("Browse Files").size(12.0).color(Color32::from_rgb(216, 222, 235)))
                                    .fill(Color32::from_rgb(26, 30, 40))
                                    .stroke(Stroke::new(1.0, Color32::from_rgb(52, 60, 76)))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new((half_w - 34.0).max(96.0), 30.0));
                                if ui.add(btn).clicked() {
                                    let _ = crate::menus::invoke(app, &ctx, "file.open", json!({}));
                                }
                            });
                        });
                });
            });

            ui.add_space(10.0);

            // Bottom Row: Team & Shared Workspace + Onboarding & Setup
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;
                ui.allocate_ui_with_layout(Vec2::new(half_w, 162.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.label(RichText::new("Team & Shared Workspace").strong().size(12.0).color(Color32::from_rgb(214, 220, 232)));
                    ui.add_space(4.0);
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::new(half_w, 134.0), Sense::click());
                    ui.painter().rect_filled(cr, CornerRadius::same(8), if cresp.hovered() { Color32::from_rgb(27, 32, 42) } else { pal::PANEL_BLACK });
                    ui.painter().rect_stroke(cr, CornerRadius::same(8), Stroke::new(1.0, if cresp.hovered() { pal::GOLD } else { Color32::from_rgb(40, 46, 58) }), egui::StrokeKind::Inside);
                    let cp = cr.center() - Vec2::new(0.0, 14.0);
                    ui.painter().circle_stroke(Pos2::new(cp.x, cp.y - 4.0), 7.0, Stroke::new(1.6, pal::GOLD_BRIGHT));
                    ui.painter().circle_stroke(Pos2::new(cp.x - 11.0, cp.y), 5.0, Stroke::new(1.4, pal::GOLD));
                    ui.painter().circle_stroke(Pos2::new(cp.x + 11.0, cp.y), 5.0, Stroke::new(1.4, pal::GOLD));
                    ui.painter().text(Pos2::new(cr.center().x, cr.bottom() - 26.0), egui::Align2::CENTER_CENTER, "Collaborative Project", egui::FontId::proportional(11.5), Color32::WHITE);
                    if cresp.clicked() {
                        start_template_project(app, "Team Collaborative Cut", 1920, 1080, 24.0);
                        switch_page(app, KalantraPage::Review);
                    }
                });

                ui.allocate_ui_with_layout(Vec2::new(half_w, 162.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.label(RichText::new("Onboarding & Setup").strong().size(12.0).color(Color32::from_rgb(214, 220, 232)));
                    ui.add_space(4.0);
                    let has_proj = app.project_open();
                    let has_media = app.session.project.items.values().any(|i| matches!(i.kind, ItemKind::Media(_)));
                    let has_seq = app.session.project.sequences().next().is_some();
                    let has_qc = !app.session.project.studio.qc_reports.is_empty();
                    let done = usize::from(has_proj) + usize::from(has_media) + usize::from(has_seq) + usize::from(has_qc);
                    egui::Frame::new()
                        .fill(pal::PANEL_BLACK)
                        .stroke(Stroke::new(1.0, Color32::from_rgb(40, 46, 58)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(half_w - 22.0, 114.0));
                            ui.label(RichText::new(format!("{done} / 4 Setup Complete")).strong().size(12.0).color(Color32::WHITE));
                            ui.add_space(4.0);
                            for (ok, lbl, pg) in [
                                (has_proj, "Project Ready", KalantraPage::Project),
                                (has_media, "Media Folder", KalantraPage::Media),
                                (has_seq, "Sequence Config", KalantraPage::Edit),
                                (has_qc, "Hardware & QC Check", KalantraPage::Export),
                            ] {
                                let mark = if ok { "✓" } else { "○" };
                                let col = if ok { pal::GOLD_BRIGHT } else { Color32::GRAY };
                                if ui.button(RichText::new(format!("{mark} {lbl}")).size(11.0).color(col)).clicked() {
                                    switch_page(app, pg);
                                }
                            }
                        });
                });
            });

            ui.add_space(10.0);
            // Direct Quick Tantra JARVIS Bar
            studio_card(ui, "Quick Tantra JARVIS Command", |ui| {
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut app.ui.kalantra.home_tantra_prompt)
                            .hint_text("Ask Tantra JARVIS anything…")
                            .desired_width((left_w - 78.0).max(140.0)),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (gold_button(ui, "Ask").clicked() || enter) && !app.ui.kalantra.home_tantra_prompt.trim().is_empty() {
                        let prompt = app.ui.kalantra.home_tantra_prompt.clone();
                        app.ui.kalantra.home_tantra_prompt.clear();
                        super::page_tantra::submit_prompt(app, &ctx, prompt);
                        switch_page(app, KalantraPage::Tantra);
                    }
                });
            });
        };

        let render_right = |ui: &mut egui::Ui, app: &mut FilmcraftApp| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Recent Projects").strong().size(13.5).color(Color32::from_rgb(220, 226, 238)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("home.sort")
                        .width(120.0)
                        .selected_text(format!("Sort: {}", app.ui.kalantra.home_sort))
                        .show_ui(ui, |ui| {
                            for s in ["Last Opened", "Name", "Pinned"] {
                                ui.selectable_value(&mut app.ui.kalantra.home_sort, s.into(), s);
                            }
                        });
                    ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.home_search).hint_text("Filter projects…").desired_width(145.0));
                });
            });
            ui.add_space(6.0);

            let q = app.ui.kalantra.home_search.trim().to_ascii_lowercase();
            let recent_paths = app.session.prefs.general.recent_projects.clone();

            let cols = if right_w >= 540.0 { 3usize } else if right_w >= 340.0 { 2 } else { 1 };
            let gap = 10.0;
            let pw = ((right_w - gap * (cols as f32 - 1.0) - 2.0) / cols as f32).floor().max(165.0);
            let ph = 160.0;

            // Show user's saved recent projects first if any exist
            let mut cards: Vec<(String, String, String, String, Option<String>, (u32, u32, f64), Color32, Color32)> = Vec::new();
            for (i, path) in recent_paths.iter().enumerate() {
                let name = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or(path).to_string();
                cards.push((
                    name,
                    format!("Saved Kalantra Project · {path}"),
                    "Project".into(),
                    "Local".into(),
                    Some(path.clone()),
                    (1920, 1080, 29.97),
                    if i % 2 == 0 { Color32::from_rgb(28, 42, 68) } else { Color32::from_rgb(56, 44, 30) },
                    pal::GOLD,
                ));
            }
            for (title, sub, dur, tag, w, h, fps, c1, c2) in SHOWCASE_PROJECTS {
                if cards.len() >= 6 {
                    break;
                }
                cards.push((title.into(), sub.into(), dur.into(), tag.into(), None, (w, h, fps), c1, c2));
            }

            let mut filtered: Vec<_> = cards
                .into_iter()
                .filter(|c| q.is_empty() || c.0.to_ascii_lowercase().contains(&q) || c.1.to_ascii_lowercase().contains(&q))
                .collect();
            if app.ui.kalantra.home_sort == "Name" {
                filtered.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));
            }

            for chunk in filtered.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (title, sub, dur, tag, real_path, (w, h, fps), c1, c2) in chunk {
                        let (cr, resp) = ui.allocate_exact_size(Vec2::new(pw, ph), Sense::click());
                        let hovered = resp.hovered();
                        let p = ui.painter();
                        p.rect_filled(cr, CornerRadius::same(8), if hovered { Color32::from_rgb(26, 31, 42) } else { pal::PANEL_BLACK });
                        p.rect_stroke(cr, CornerRadius::same(8), Stroke::new(1.0, if hovered { pal::GOLD } else { Color32::from_rgb(40, 46, 58) }), egui::StrokeKind::Inside);

                        // 16:9 Painted Poster Preview inside upper 94px
                        let thumb = Rect::from_min_size(cr.min + Vec2::new(4.0, 4.0), Vec2::new(pw - 8.0, 94.0));
                        p.rect_filled(thumb, CornerRadius::same(5), *c1);
                        p.circle_filled(Pos2::new(thumb.right() - 36.0, thumb.top() + 28.0), 42.0, Color32::from_rgba_unmultiplied(c2.r(), c2.g(), c2.b(), 120));
                        p.circle_filled(Pos2::new(thumb.left() + 34.0, thumb.bottom() - 18.0), 28.0, Color32::from_rgba_unmultiplied(212, 168, 83, 45));

                        // Duration pill top-right
                        let dur_r = Rect::from_min_size(Pos2::new(thumb.right() - 42.0, thumb.top() + 6.0), Vec2::new(36.0, 16.0));
                        p.rect_filled(dur_r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(10, 12, 16, 210));
                        p.text(dur_r.center(), egui::Align2::CENTER_CENTER, dur, egui::FontId::proportional(9.5), Color32::WHITE);

                        // Center Play circle
                        let pc = thumb.center();
                        p.circle_filled(pc, 14.0, Color32::from_rgba_unmultiplied(12, 14, 18, 175));
                        p.circle_stroke(pc, 14.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 95)));
                        p.text(pc + Vec2::new(1.0, 0.0), egui::Align2::CENTER_CENTER, "▶", egui::FontId::proportional(10.0), Color32::WHITE);

                        // Scrubber bar at bottom of thumbnail
                        p.line_segment([Pos2::new(thumb.left() + 8.0, thumb.bottom() - 6.0), Pos2::new(thumb.right() - 8.0, thumb.bottom() - 6.0)], Stroke::new(2.0, Color32::from_rgb(48, 54, 68)));
                        p.line_segment([Pos2::new(thumb.left() + 8.0, thumb.bottom() - 6.0), Pos2::new(thumb.left() + thumb.width() * 0.45, thumb.bottom() - 6.0)], Stroke::new(2.0, pal::GOLD_BRIGHT));

                        // Title, Subtitle & Tag Badge (clipped cleanly inside card)
                        let cp = ui.painter_at(cr.shrink2(Vec2::new(4.0, 2.0)));
                        let title_max_r = Rect::from_min_max(Pos2::new(cr.left() + 8.0, thumb.bottom() + 4.0), Pos2::new(cr.right() - 56.0, thumb.bottom() + 26.0));
                        let tp = ui.painter_at(title_max_r);
                        tp.text(Pos2::new(cr.left() + 8.0, thumb.bottom() + 15.0), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(11.5), Color32::WHITE);
                        cp.text(Pos2::new(cr.left() + 8.0, thumb.bottom() + 38.0), egui::Align2::LEFT_CENTER, sub, egui::FontId::proportional(9.5), Color32::from_rgb(138, 148, 166));

                        let badge_r = Rect::from_min_size(Pos2::new(cr.right() - 52.0, thumb.bottom() + 7.0), Vec2::new(44.0, 16.0));
                        p.rect_filled(badge_r, CornerRadius::same(3), Color32::from_rgba_unmultiplied(212, 168, 83, 35));
                        p.rect_stroke(badge_r, CornerRadius::same(3), Stroke::new(0.8, pal::GOLD), egui::StrokeKind::Inside);
                        p.text(badge_r.center(), egui::Align2::CENTER_CENTER, tag, egui::FontId::proportional(8.5), pal::GOLD_BRIGHT);

                        if resp.clicked() {
                            if let Some(p_str) = real_path {
                                let _ = app.session.execute("file.open", json!({"path": p_str}));
                                switch_page(app, KalantraPage::Edit);
                            } else {
                                start_template_project(app, title, *w, *h, *fps);
                            }
                        }
                    }
                });
                ui.add_space(gap);
            }
        };

        if stacked {
            render_left(ui, app);
            ui.add_space(12.0);
            render_right(ui, app);
        } else {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.allocate_ui_with_layout(Vec2::new(left_w, 460.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    render_left(ui, app);
                });
                ui.allocate_ui_with_layout(Vec2::new(right_w, 460.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    render_right(ui, app);
                });
            });
        }
    });
}
