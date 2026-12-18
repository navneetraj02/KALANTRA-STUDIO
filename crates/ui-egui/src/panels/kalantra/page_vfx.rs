//! Page 09 — VFX, Compositing & 3D Studio: interactive Fusion-style Node Graph synced live
//! to the selected clip's render pipeline with socket-to-socket wiring, disconnect/remove,
//! cycle detection, Roto Masks, 2D/Planar Tracker, EXR AOV channels, and 3D Camera/Light Rig.

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use filmcraft_project::kalantra::{VfxNodeGraph, VfxNodeKind};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let top_h = (rect.height() * 0.48).clamp(220.0, 460.0);
    let top_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_h));
    let bot_rect = Rect::from_min_max(egui::pos2(rect.left(), top_rect.bottom()), rect.max);

    let insp_w = (top_rect.width() * 0.34).clamp(290.0, 440.0);
    let viewers_w = top_rect.width() - insp_w;
    let mon1_rect = Rect::from_min_size(top_rect.min, Vec2::new(viewers_w * 0.54, top_rect.height()));
    let mon2_rect = Rect::from_min_size(Pos2::new(mon1_rect.right(), top_rect.top()), Vec2::new(viewers_w * 0.46, top_rect.height()));
    let insp_rect = Rect::from_min_max(Pos2::new(mon2_rect.right(), top_rect.top()), top_rect.max);

    crate::panels::monitor::show(app, ui, mon1_rect, crate::panels::monitor::Which::Program);

    // Viewer 2: Alpha Matte / Key Monitor matching Image 7
    let mut matte_ui = ui.new_child(egui::UiBuilder::new().max_rect(mon2_rect.shrink(4.0)));
    studio_card(&mut matte_ui, "Alpha Matte / Key Monitor", |ui| {
        let chroma_on = app
            .session
            .state
            .selection
            .first()
            .copied()
            .or_else(|| app.session.active_sequence().and_then(|q| q.video_tracks.iter().flat_map(|t| t.items.iter()).next().map(|i| i.id)))
            .and_then(|cid| app.session.active_sequence().and_then(|q| q.find_item(cid)))
            .is_some_and(|(_, it)| it.effects.iter().any(|e| e.effect == "ultra_key"));
        let (mr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), (ui.available_height() - 22.0).max(90.0)), egui::Sense::hover());
        let mp = ui.painter();
        mp.rect_filled(mr, CornerRadius::same(4), if chroma_on { Color32::from_rgb(8, 10, 12) } else { Color32::from_rgb(16, 18, 24) });
        mp.rect_stroke(mr, CornerRadius::same(4), Stroke::new(1.0, Color32::from_rgb(38, 43, 54)), egui::StrokeKind::Inside);
        let c = mr.center();
        // Crisp silhouette matte preview reflecting Tolerance/Choke sliders
        let matte_r = ((app.ui.kalantra.chroma_tolerance as f32 / 100.0) * 18.0 + 26.0).clamp(18.0, mr.height() * 0.36);
        let feather_alpha = if chroma_on { 245 } else { 90 };
        mp.circle_filled(Pos2::new(c.x, c.y - matte_r * 0.55), matte_r * 0.45, Color32::from_rgba_unmultiplied(245, 245, 248, feather_alpha));
        mp.rect_filled(
            Rect::from_center_size(Pos2::new(c.x, c.y + matte_r * 0.35), Vec2::new(matte_r * 1.4, matte_r * 1.15)),
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(245, 245, 248, feather_alpha),
        );
        mp.rect_stroke(
            Rect::from_center_size(c, Vec2::new(matte_r * 2.1, matte_r * 2.2)),
            CornerRadius::same(2),
            Stroke::new(1.0, pal::GOLD),
            egui::StrokeKind::Inside,
        );
        ui.label(
            RichText::new(if chroma_on {
                format!("Key: Active · Tol {:.0}% · Choke {:.0}%", app.ui.kalantra.chroma_tolerance, app.ui.kalantra.chroma_choke)
            } else {
                "Enable Green Screen to isolate live alpha matte".into()
            })
            .small()
            .color(if chroma_on { pal::GOLD_BRIGHT } else { Color32::GRAY }),
        );
    });

    let selected_clip = app.session.state.selection.first().copied().or_else(|| {
        app.session
            .active_sequence()
            .and_then(|q| q.video_tracks.iter().flat_map(|t| t.items.iter()).next().map(|i| i.id))
    });
    let mut insp_ui = ui.new_child(egui::UiBuilder::new().max_rect(insp_rect.shrink(6.0)));
    insp_ui.vertical(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("09 · VFX & GREEN SCREEN").strong().color(pal::GOLD_BRIGHT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (id, label) in [
                    ("Roto/3D", "Masks & 3D"),
                    ("Tracker", "Tracker"),
                    ("Nodes", "Node Inspector"),
                    ("chroma", "Green Screen"),
                ] {
                    if ui.selectable_label(app.ui.kalantra.vfx_tab == id, label).clicked() {
                        app.ui.kalantra.vfx_tab = id.into();
                    }
                }
            });
        });
        ui.separator();

        let Some(clip) = selected_clip else {
            studio_card(ui, "KineMaster / Ultra Chroma Key Studio (Green & Blue Screen)", |ui| {
                ui.label(RichText::new("No clip on V1 yet — initialize a studio plate to start Green Screen & Node Compositing immediately.").color(Color32::LIGHT_GRAY));
                ui.add_space(6.0);
                if gold_button(ui, "⚡ Initialize VFX Green Screen Clip").clicked()
                    && let Some(cid) = super::ensure_clip_ready(app)
                {
                    let _ = app.session.execute("kalantra.vfx.init", json!({"clip": cid}));
                    let _ = app.session.execute(
                        "kalantra.vfx.applyChromaKey",
                        json!({"clip": cid, "color": app.ui.kalantra.chroma_color, "tolerance": app.ui.kalantra.chroma_tolerance, "soften": app.ui.kalantra.chroma_soften, "choke": app.ui.kalantra.chroma_choke}),
                    );
                    app.ui.status = "Initialized VFX Clip & Green Screen Keyer".into();
                }
            });
            return;
        };

        let graph = app
            .session
            .project
            .studio
            .node_graphs
            .get(&clip)
            .cloned()
            .unwrap_or_else(VfxNodeGraph::default_pipeline);

        if app.ui.kalantra.vfx_tab == "chroma" {
            studio_card(ui, "KineMaster / Ultra Chroma Key Studio (Green & Blue Screen)", |ui| {
                ui.horizontal_wrapped(|ui| {
                    if gold_button(ui, "⚡ Enable Green Screen").clicked() {
                        app.ui.kalantra.chroma_color = [0.0, 0.69, 0.25, 1.0];
                        let _ = app.session.execute(
                            "kalantra.vfx.applyChromaKey",
                            json!({
                                "clip": clip.0,
                                "color": app.ui.kalantra.chroma_color,
                                "tolerance": app.ui.kalantra.chroma_tolerance,
                                "soften": app.ui.kalantra.chroma_soften,
                                "choke": app.ui.kalantra.chroma_choke,
                                "output": app.ui.kalantra.chroma_output,
                            }),
                        );
                        app.ui.status = "Green Screen Chroma Key active on clip".into();
                    }
                    if royal_button(ui, "Blue Screen").clicked() {
                        app.ui.kalantra.chroma_color = [0.0, 0.28, 0.78, 1.0];
                        let _ = app.session.execute(
                            "kalantra.vfx.applyChromaKey",
                            json!({"clip": clip.0, "color": app.ui.kalantra.chroma_color, "tolerance": app.ui.kalantra.chroma_tolerance, "soften": app.ui.kalantra.chroma_soften, "choke": app.ui.kalantra.chroma_choke, "output": app.ui.kalantra.chroma_output}),
                        );
                        app.ui.status = "Blue Screen Chroma Key active on clip".into();
                    }
                    if ui.button("AI Replacement BG").clicked() {
                        let _ = app.session.execute("kalantra.gen.generate", json!({"modality": "Image", "prompt": "Cinematic studio background plate", "insert": true}));
                        app.ui.status = "Generated replacement background plate".into();
                    }
                });
                ui.add_space(4.0);
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.label("Key Color:");
                    let mut rgb = [app.ui.kalantra.chroma_color[0], app.ui.kalantra.chroma_color[1], app.ui.kalantra.chroma_color[2]];
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        app.ui.kalantra.chroma_color = [rgb[0], rgb[1], rgb[2], 1.0];
                        changed = true;
                    }
                    ui.label("View:");
                    for (idx, lbl) in [(0u32, "Composite"), (1, "Alpha Matte"), (2, "Spill Map")] {
                        if ui.selectable_label(app.ui.kalantra.chroma_output == idx, lbl).clicked() {
                            app.ui.kalantra.chroma_output = idx;
                            changed = true;
                        }
                    }
                });
                let tol_r = ui.add(egui::Slider::new(&mut app.ui.kalantra.chroma_tolerance, 0.0..=100.0).text("Similarity / Tolerance"));
                let sof_r = ui.add(egui::Slider::new(&mut app.ui.kalantra.chroma_soften, 0.0..=100.0).text("Edge Feather / Smooth"));
                let chk_r = ui.add(egui::Slider::new(&mut app.ui.kalantra.chroma_choke, 0.0..=100.0).text("Matte Choke / Spill Clean"));
                for sr in [&tol_r, &sof_r, &chk_r] {
                    if sr.drag_stopped() || (sr.changed() && !sr.dragged()) {
                        changed = true;
                    }
                }
                if changed {
                    let _ = app.session.execute(
                        "kalantra.vfx.applyChromaKey",
                        json!({
                            "clip": clip.0,
                            "color": app.ui.kalantra.chroma_color,
                            "tolerance": app.ui.kalantra.chroma_tolerance,
                            "soften": app.ui.kalantra.chroma_soften,
                            "choke": app.ui.kalantra.chroma_choke,
                            "output": app.ui.kalantra.chroma_output,
                        }),
                    );
                }
            });
        } else if app.ui.kalantra.vfx_tab == "Tracker" {
            studio_card(ui, "2D / Planar Tracker & Stabilizer", |ui| {
                ui.horizontal(|ui| {
                    if royal_button(ui, "+ Add Tracker Point").clicked() {
                        let _ = app.session.execute("kalantra.vfx.trackPoint", json!({"clip": clip.0, "name": format!("Point {}", graph.tracker_points.len() + 1)}));
                    }
                    if ui.button("Apply Warp Stabilizer").clicked() {
                        let _ = app.session.execute("effects.apply", json!({"clips": [clip.0], "effect": "warp_stabilizer"}));
                    }
                });
                ui.add_space(4.0);
                for pt in &graph.tracker_points {
                    ui.label(format!("• {} ({:.2}, {:.2}) conf {:.0}% [Stabilized: {}]", pt.name, pt.x, pt.y, pt.confidence * 100.0, pt.stabilized));
                }
            });
        } else if app.ui.kalantra.vfx_tab == "Roto/3D" {
            studio_card(ui, "Roto Masks, EXR AOV & 3D Scene Rig", |ui| {
                ui.horizontal_wrapped(|ui| {
                    if royal_button(ui, "+ Polygon Mask").clicked() {
                        let _ = app.session.execute("kalantra.vfx.addNode", json!({"clip": clip.0, "kind": "PolygonMask"}));
                    }
                    if ui.button("+ Chroma Keyer").clicked() {
                        let _ = app.session.execute("kalantra.vfx.addNode", json!({"clip": clip.0, "kind": "ChromaKey"}));
                    }
                    if ui.button("+ 3D Camera").clicked() {
                        let _ = app.session.execute("kalantra.vfx.addNode", json!({"clip": clip.0, "kind": "Camera3D"}));
                    }
                    if ui.button("+ 3D Light Rig").clicked() {
                        let _ = app.session.execute("kalantra.vfx.addNode", json!({"clip": clip.0, "kind": "Light3D"}));
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("EXR AOV:");
                    for aov in ["RGBA", "Diffuse", "Specular", "Z-Depth", "Normals", "MotionVectors"] {
                        if ui.selectable_label(graph.active_exr_aov == aov, aov).clicked() {
                            let _ = app.session.execute("kalantra.vfx.setAov", json!({"clip": clip.0, "aov": aov}));
                        }
                    }
                });
            });
        } else {
            studio_card(ui, "Node Parameter & Edge Inspector", |ui| {
                let sel_id = app.ui.kalantra.vfx_selected_node.unwrap_or(2);
                if let Some(node) = graph.nodes.iter().find(|n| n.id == sel_id) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&node.label).strong().color(pal::GOLD_BRIGHT));
                        ui.label(format!("({})", node.kind.label()));
                        if ui.button(if node.enabled { "Enabled" } else { "Bypassed" }).clicked() {
                            let _ = app.session.execute("kalantra.vfx.toggleNode", json!({"clip": clip.0, "node": node.id}));
                        }
                        if !matches!(node.kind, VfxNodeKind::MediaIn | VfxNodeKind::MediaOut) && ui.button("Delete").clicked() {
                            let _ = app.session.execute("kalantra.vfx.removeNode", json!({"clip": clip.0, "node": node.id}));
                        }
                        let connect_lbl = match app.ui.kalantra.vfx_connect_from {
                            Some(src) if src == node.id => "Cancel Wire",
                            Some(_) => "Connect Here",
                            None => "Wire Out →",
                        };
                        if royal_button(ui, connect_lbl).clicked() {
                            match app.ui.kalantra.vfx_connect_from {
                                Some(src) if src == node.id => app.ui.kalantra.vfx_connect_from = None,
                                Some(src) => {
                                    if let Err(e) = app.session.execute("kalantra.vfx.connect", json!({"clip": clip.0, "from": src, "to": node.id})) {
                                        app.ui.status = e.to_string();
                                    }
                                    app.ui.kalantra.vfx_connect_from = None;
                                }
                                None => app.ui.kalantra.vfx_connect_from = Some(node.id),
                            }
                        }
                    });
                    ui.add_space(4.0);
                    if node.params.is_empty() {
                        ui.label(RichText::new("Pass-through / structural node").color(Color32::GRAY));
                    } else {
                        for (pname, pval) in &node.params {
                            let mut val = *pval;
                            let (min, max) = match pname.as_str() {
                                "scale" | "opacity" | "saturation" => (0.0, 300.0),
                                "rotation" => (-360.0, 360.0),
                                "exposure" => (-5.0, 5.0),
                                "contrast" | "curvature" => (-100.0, 100.0),
                                "brightness" => (0.0, 255.0),
                                _ => (0.0, 100.0),
                            };
                            ui.horizontal(|ui| {
                                ui.label(format!("{pname}:"));
                                let sr = ui.add(egui::Slider::new(&mut val, min..=max));
                                if sr.drag_stopped() || (sr.changed() && !sr.dragged()) {
                                    let _ = app.session.execute("kalantra.vfx.setParam", json!({"clip": clip.0, "node": node.id, "param": pname, "value": val}));
                                }
                            });
                        }
                    }
                    // Show outgoing edges with Disconnect
                    for e in graph.edges.iter().filter(|e| e.from_node == node.id) {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Wire → Node #{}", e.to_node)).size(10.5).color(pal::ROYAL_BLUE_BRIGHT));
                            if ui.small_button("Disconnect").clicked() {
                                let _ = app.session.execute("kalantra.vfx.disconnect", json!({"clip": clip.0, "from": e.from_node, "to": e.to_node}));
                            }
                        });
                    }
                } else {
                    ui.label("Click any node in the graph below to inspect and edit.");
                }
            });
        }
    });

    // Bottom: Interactive Fusion-style Node Graph
    ui.painter().rect_filled(bot_rect, CornerRadius::ZERO, pal::OBSIDIAN_BG);
    ui.painter().line_segment(
        [egui::pos2(bot_rect.left(), bot_rect.top()), egui::pos2(bot_rect.right(), bot_rect.top())],
        Stroke::new(1.0, pal::BORDER_ROYAL),
    );

    let toolbar_h = 34.0;
    let tb_rect = Rect::from_min_size(bot_rect.min, Vec2::new(bot_rect.width(), toolbar_h));
    let canvas_rect = Rect::from_min_max(egui::pos2(bot_rect.left(), tb_rect.bottom()), bot_rect.max);

    let mut tb_ui = ui.new_child(egui::UiBuilder::new().max_rect(tb_rect.shrink2(Vec2::new(10.0, 4.0))));
    tb_ui.horizontal_centered(|ui| {
        ui.label(RichText::new("FUSION NODE GRAPH").strong().size(11.5).color(pal::GOLD_BRIGHT));
        ui.separator();
        if let Some(clip) = selected_clip {
            for kind in [
                VfxNodeKind::Transform,
                VfxNodeKind::ColorCorrect,
                VfxNodeKind::GaussianBlur,
                VfxNodeKind::Glow,
                VfxNodeKind::ChromaKey,
                VfxNodeKind::PolygonMask,
                VfxNodeKind::LensDistort,
                VfxNodeKind::DepthBlur,
                VfxNodeKind::Merge,
            ] {
                if ui.small_button(format!("+ {}", kind.label())).clicked() {
                    let _ = app.session.execute("kalantra.vfx.addNode", json!({"clip": clip.0, "kind": kind.label()}));
                }
            }
            if gold_button(ui, "Reset / Init Graph").clicked() {
                let _ = app.session.execute("kalantra.vfx.init", json!({"clip": clip.0}));
            }
        } else {
            if gold_button(ui, "Initialize VFX Node Pipeline").clicked()
                && let Some(cid) = super::ensure_clip_ready(app)
            {
                let _ = app.session.execute("kalantra.vfx.init", json!({"clip": cid}));
            }
        }
    });

    let Some(clip) = selected_clip else { return };
    let mut graph = app
        .session
        .project
        .studio
        .node_graphs
        .get(&clip)
        .cloned()
        .unwrap_or_else(VfxNodeGraph::default_pipeline);

    let painter = ui.painter_at(canvas_rect);
    let step = 28.0;
    let mut gx = canvas_rect.left();
    while gx < canvas_rect.right() {
        painter.line_segment([Pos2::new(gx, canvas_rect.top()), Pos2::new(gx, canvas_rect.bottom())], Stroke::new(0.5, Color32::from_rgb(20, 24, 34)));
        gx += step;
    }
    let mut gy = canvas_rect.top();
    while gy < canvas_rect.bottom() {
        painter.line_segment([Pos2::new(canvas_rect.left(), gy), Pos2::new(canvas_rect.right(), gy)], Stroke::new(0.5, Color32::from_rgb(20, 24, 34)));
        gy += step;
    }

    // Key & Composite backdrop frame matching Image 7
    let group_r = Rect::from_min_size(Pos2::new(canvas_rect.left() + 260.0, canvas_rect.top() + 18.0), Vec2::new((canvas_rect.width() - 480.0).max(160.0), (canvas_rect.height() - 36.0).max(80.0)));
    painter.rect_filled(group_r, CornerRadius::same(6), Color32::from_rgba_unmultiplied(224, 169, 72, 12));
    painter.rect_stroke(group_r, CornerRadius::same(6), Stroke::new(1.0, Color32::from_rgba_unmultiplied(224, 169, 72, 70)), egui::StrokeKind::Inside);
    painter.text(Pos2::new(group_r.left() + 8.0, group_r.top() + 6.0), egui::Align2::LEFT_TOP, "Key & Composite", egui::FontId::proportional(10.0), pal::GOLD);

    // Bottom-right Easing Spline Preview inset
    let ease_r = Rect::from_min_size(Pos2::new(canvas_rect.right() - 166.0, canvas_rect.top() + 18.0), Vec2::new(150.0, 92.0));
    if ease_r.left() > group_r.left() + 80.0 {
        painter.rect_filled(ease_r, CornerRadius::same(6), Color32::from_rgb(16, 19, 25));
        painter.rect_stroke(ease_r, CornerRadius::same(6), Stroke::new(1.0, Color32::from_rgb(42, 48, 60)), egui::StrokeKind::Inside);
        let mut pts = Vec::with_capacity(20);
        for i in 0..=18 {
            let t = i as f32 / 18.0;
            let yv = t * t * (3.0 - 2.0 * t);
            pts.push(Pos2::new(ease_r.left() + 10.0 + t * (ease_r.width() - 20.0), ease_r.bottom() - 10.0 - yv * (ease_r.height() - 22.0)));
        }
        painter.add(egui::Shape::line(pts, Stroke::new(1.6, pal::GOLD_BRIGHT)));
    }

    let node_size = Vec2::new(124.0, 48.0);
    let node_pos = |pos: [f32; 2]| Pos2::new(canvas_rect.left() + pos[0], canvas_rect.top() + pos[1]);

    for edge in &graph.edges {
        let from = graph.nodes.iter().find(|n| n.id == edge.from_node);
        let to = graph.nodes.iter().find(|n| n.id == edge.to_node);
        if let (Some(f), Some(t)) = (from, to) {
            let p1 = node_pos(f.pos) + Vec2::new(node_size.x, node_size.y * 0.5);
            let p2 = node_pos(t.pos) + Vec2::new(0.0, node_size.y * 0.5);
            let mid_x = (p1.x + p2.x) * 0.5;
            let bezier = egui::epaint::CubicBezierShape::from_points_stroke(
                [p1, Pos2::new(mid_x, p1.y), Pos2::new(mid_x, p2.y), p2],
                false,
                Color32::TRANSPARENT,
                Stroke::new(2.0, pal::GOLD),
            );
            painter.add(bezier);
        }
    }

    let mut moved = false;
    let child_ui = ui.new_child(egui::UiBuilder::new().max_rect(canvas_rect));
    for node in &mut graph.nodes {
        let r = Rect::from_min_size(node_pos(node.pos), node_size);
        let resp = child_ui.interact(r, egui::Id::unique(("vfx.node", clip.0, node.id)), Sense::click_and_drag());
        if resp.clicked() {
            app.ui.kalantra.vfx_selected_node = Some(node.id);
        }
        if resp.dragged() {
            node.pos[0] = (node.pos[0] + resp.drag_delta().x).clamp(8.0, (canvas_rect.width() - node_size.x - 8.0).max(8.0));
            node.pos[1] = (node.pos[1] + resp.drag_delta().y).clamp(8.0, (canvas_rect.height() - node_size.y - 8.0).max(8.0));
            moved = true;
        }
        let selected = app.ui.kalantra.vfx_selected_node == Some(node.id);
        let wiring = app.ui.kalantra.vfx_connect_from == Some(node.id);
        let fill = if !node.enabled {
            Color32::from_rgb(20, 22, 28)
        } else if selected {
            pal::ROYAL_BLUE_DEEP
        } else {
            pal::PANEL_BLACK
        };
        let stroke = Stroke::new(if selected || wiring { 2.0 } else { 1.0 }, if wiring { Color32::LIGHT_GREEN } else if selected { pal::GOLD_BRIGHT } else { pal::ROYAL_BLUE });
        painter.rect(r, CornerRadius::same(5), fill, stroke, egui::StrokeKind::Inside);
        let head = Rect::from_min_size(r.min, Vec2::new(r.width(), 16.0));
        painter.rect_filled(head, CornerRadius::same(4), if node.enabled { pal::ROYAL_BLUE } else { Color32::DARK_GRAY });
        painter.text(head.left_center() + Vec2::new(6.0, 0.0), egui::Align2::LEFT_CENTER, &node.label, egui::FontId::proportional(11.0), Color32::WHITE);
        painter.text(
            r.left_bottom() + Vec2::new(6.0, -14.0),
            egui::Align2::LEFT_CENTER,
            if node.enabled { node.kind.label() } else { "BYPASSED" },
            egui::FontId::proportional(10.5),
            if node.enabled { pal::GOLD_BRIGHT } else { Color32::GRAY },
        );
        painter.circle_filled(Pos2::new(r.left(), r.center().y), 4.0, pal::ROYAL_BLUE_BRIGHT);
        painter.circle_filled(Pos2::new(r.right(), r.center().y), 4.0, pal::GOLD_BRIGHT);
    }

    if moved {
        let mut proj = (*app.session.project).clone();
        proj.studio.node_graphs.insert(clip, graph);
        app.session.project = std::sync::Arc::new(proj);
    }
}
