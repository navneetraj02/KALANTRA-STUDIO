//! Page 08 — Fairlight Audio Post, Parametric EQ Graph & Track Mixer (Matches Image 6 1-to-1):
//! - Top strip with Mode tabs, quick DSP chain (+EQ, +Compressor, +Limiter, +DeNoise, +Reverb), ADR & Stem Split
//! - Upper 3-column studio: Left 20Hz-20kHz Parametric EQ Graph & Spectrum Analyzer |
//!   Center Program Monitor | Right Live Track Mixer (Ch1/Ch2/Ch3/Master faders & Mute/Solo)
//! - Bottom: Live Timeline / Project Bin / LUFS Meters dock area.

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

fn apply_audio_fx(app: &mut FilmcraftApp, eff: &str) {
    let Some(clip) = super::ensure_clip_ready(app) else {
        return;
    };
    match app.session.execute("effects.apply", json!({"clips": [clip], "effect": eff})) {
        Ok(_) => app.ui.status = format!("Applied {eff} to clip #{clip}"),
        Err(e) => app.ui.status = e.to_string(),
    }
}

pub fn show_full(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let top_h = 72.0;
    let upper_h = ((rect.height() - top_h) * 0.48).clamp(210.0, 360.0);

    let top_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_h));
    let upper_rect = Rect::from_min_size(Pos2::new(rect.left(), top_rect.bottom()), Vec2::new(rect.width(), upper_h));
    let bot_rect = Rect::from_min_max(Pos2::new(rect.left(), upper_rect.bottom()), rect.max);

    // 1. Top Bar: Mode Tabs + Quick DSP Pills
    ui.painter().rect_filled(top_rect, CornerRadius::ZERO, pal::CHROME_BLACK);
    ui.painter().line_segment([Pos2::new(top_rect.left(), top_rect.bottom()), Pos2::new(top_rect.right(), top_rect.bottom())], Stroke::new(1.0, pal::BORDER_ROYAL));
    let mut top_ui = ui.new_child(egui::UiBuilder::new().max_rect(top_rect.shrink2(Vec2::new(10.0, 4.0))));
    top_ui.vertical(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("08 · AUDIO POST & FAIRLIGHT").strong().size(12.0).color(pal::GOLD_BRIGHT));
            ui.separator();
            for (id, label) in [
                ("eq", "Parametric EQ Graph"),
                ("dynamics", "Dynamics & Stems"),
                ("meters", "Loudness & ADR"),
            ] {
                let active = app.ui.kalantra.audio_graph_tab == id;
                let btn = egui::Button::new(RichText::new(label).size(11.0).strong().color(if active { pal::OBSIDIAN_BG } else { Color32::WHITE }))
                    .fill(if active { pal::GOLD } else { Color32::from_rgb(26, 30, 40) })
                    .corner_radius(CornerRadius::same(4));
                if ui.add(btn).clicked() {
                    app.ui.kalantra.audio_graph_tab = id.into();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if gold_button(ui, "Track Mixer").clicked() {
                    app.show_panel(crate::dock::PanelKind::AudioTrackMixer);
                }
                if ui.button("Essential Sound").clicked() {
                    app.show_panel(crate::dock::PanelKind::EssentialSound);
                }
                if ui.button("Meters").clicked() {
                    app.show_panel(crate::dock::PanelKind::AudioMeters);
                }
            });
        });
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            if royal_button(ui, "+ Parametric EQ").clicked() {
                apply_audio_fx(app, "parametric_eq");
            }
            if ui.button("+ Compressor / Dynamics").clicked() {
                apply_audio_fx(app, "dynamics");
            }
            if ui.button("+ Hard Limiter (-1 dBTP)").clicked() {
                apply_audio_fx(app, "hard_limiter");
            }
            if ui.button("+ Adaptive DeNoise").clicked() {
                apply_audio_fx(app, "adaptive_noise_reduction");
            }
            if ui.button("+ Studio Reverb").clicked() {
                apply_audio_fx(app, "studio_reverb");
            }
            ui.separator();
            if ui.button("Clip Gain (G)").clicked() {
                let _ = super::ensure_clip_ready(app);
                let ctx = ui.ctx().clone();
                let _ = crate::menus::invoke(app, &ctx, "clip.audioGain", json!({}));
            }
            let rec = app.session.voiceover.recording();
            if royal_button(ui, if rec { "■ Stop ADR / Voice" } else { "● Record ADR / Voice" }).clicked() {
                let _ = super::ensure_clip_ready(app);
                let _ = crate::panels::voiceover::toggle(app, None);
            }
            if gold_button(ui, "Measure LUFS / True Peak").clicked() {
                match app.session.execute("kalantra.qc.run", json!({})) {
                    Ok(r) => {
                        let lufs = r.get("integratedLufs").and_then(serde_json::Value::as_f64).unwrap_or(-24.0);
                        let peak = r.get("truePeakDb").and_then(serde_json::Value::as_f64).unwrap_or(-6.0);
                        app.ui.status = format!("Audio Mix: {lufs:.1} LUFS · True Peak {peak:.1} dBTP");
                    }
                    Err(e) => app.ui.status = e.to_string(),
                }
            }
            if ui.button("Split AI Stems").clicked() {
                let _ = app.session.execute("kalantra.gen.generate", json!({"modality": "Music", "operation": "StemSplit", "prompt": "4-stem audio separation", "insert": true}));
            }
        });
    });

    // 2. Upper 3-Column Row: Parametric EQ Graph | Program Monitor | Audio Track Mixer
    let left_w = (upper_rect.width() * 0.36).clamp(270.0, 480.0);
    let right_w = (upper_rect.width() * 0.33).clamp(260.0, 440.0);
    let eq_r = Rect::from_min_size(upper_rect.min, Vec2::new(left_w, upper_rect.height()));
    let prg_r = Rect::from_min_size(Pos2::new(eq_r.right(), upper_rect.top()), Vec2::new((upper_rect.width() - left_w - right_w).max(200.0), upper_rect.height()));
    let mix_r = Rect::from_min_max(Pos2::new(prg_r.right(), upper_rect.top()), upper_rect.max);

fn ensure_and_set_audio_param(app: &mut FilmcraftApp, eff: &str, param: &str, val: f64, merge: bool) {
    let Some(clip) = super::ensure_clip_ready(app) else {
        return;
    };
    let has_eff = app
        .session
        .active_sequence()
        .and_then(|q| q.find_item(filmcraft_project::ClipId(clip)))
        .is_some_and(|(_, item)| item.effects.iter().any(|e| e.effect == eff));
    if !has_eff {
        let _ = app.session.execute("effects.apply", json!({"clips": [clip], "effect": eff}));
    }
    let _ = app.session.execute("effects.setParam", json!({"clip": clip, "effect": eff, "param": param, "value": val, "merge": merge}));
}

fn read_audio_param(app: &FilmcraftApp, eff: &str, param: &str, default: f64) -> f64 {
    let clip = app.session.state.selection.first().copied().or_else(|| {
        app.session
            .active_sequence()
            .and_then(|q| q.video_tracks.iter().chain(q.audio_tracks.iter()).flat_map(|t| t.items.iter()).next().map(|i| i.id))
    });
    clip.and_then(|cid| app.session.active_sequence().and_then(|q| q.find_item(cid)))
        .and_then(|(_, it)| it.effects.iter().find(|e| e.effect == eff))
        .and_then(|eff| eff.param(param))
        .and_then(|p| match p.value {
            filmcraft_project::ParamValue::Float(v) => Some(v),
            _ => None,
        })
        .unwrap_or(default)
}

fn show_eq_tab(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    studio_card(ui, "Parametric EQ Graph · 20Hz - 20kHz Interactive", |ui| {
        let bands: [(&str, &str, f64, f64, Color32, &str); 5] = [
            ("b1_freq", "b1_gain", 200.0, 0.0, Color32::from_rgb(176, 110, 230), "B1"),
            ("b2_freq", "b2_gain", 500.0, 0.0, pal::GOLD_BRIGHT, "B2"),
            ("mid_freq", "mid_gain", 1000.0, 0.0, Color32::from_rgb(95, 220, 145), "M3"),
            ("b4_freq", "b4_gain", 2000.0, 0.0, Color32::from_rgb(70, 175, 240), "B4"),
            ("b5_freq", "b5_gain", 5000.0, 0.0, Color32::from_rgb(205, 110, 230), "B5"),
        ];
        let mut live: Vec<(&str, &str, f32, f32, Color32, &str)> = bands
            .iter()
            .map(|(fp, gp, df, dg, col, num)| {
                let f = read_audio_param(app, "parametric_eq", fp, *df).clamp(20.0, 20000.0) as f32;
                let g = read_audio_param(app, "parametric_eq", gp, *dg).clamp(-24.0, 24.0) as f32;
                (*fp, *gp, f, g, *col, *num)
            })
            .collect();

        let gh = (ui.available_height() - 34.0).max(96.0);
        let (gr, gresp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), gh), Sense::click_and_drag());
        let p = ui.painter();
        p.rect_filled(gr, CornerRadius::same(4), pal::OBSIDIAN_BG);
        p.rect_stroke(gr, CornerRadius::same(4), Stroke::new(1.0, pal::BORDER_ROYAL), egui::StrokeKind::Inside);

        let mid_y = gr.center().y;
        let inner_w = (gr.width() - 16.0).max(40.0);
        let inner_h = (gr.height() * 0.38).max(20.0);
        p.line_segment([Pos2::new(gr.left() + 6.0, mid_y), Pos2::new(gr.right() - 6.0, mid_y)], Stroke::new(0.8, Color32::from_rgb(52, 60, 74)));
        for f_u in [0.16f32, 0.34, 0.52, 0.70, 0.86] {
            let x = gr.left() + 8.0 + f_u * inner_w;
            p.line_segment([Pos2::new(x, gr.top() + 6.0), Pos2::new(x, gr.bottom() - 6.0)], Stroke::new(0.5, Color32::from_rgb(30, 35, 46)));
        }

        let freq_to_u = |hz: f32| ((hz.clamp(20.0, 20000.0).ln() - 20.0f32.ln()) / (20000.0f32.ln() - 20.0f32.ln())).clamp(0.0, 1.0);
        let u_to_freq = |u: f32| (20.0f32.ln() + u.clamp(0.0, 1.0) * (20000.0f32.ln() - 20.0f32.ln())).exp().clamp(20.0, 20000.0);

        if (gresp.clicked() || gresp.dragged())
            && let Some(pos) = gresp.interact_pointer_pos()
        {
            let u = ((pos.x - (gr.left() + 8.0)) / inner_w).clamp(0.0, 1.0);
            let new_freq = u_to_freq(u) as f64;
            let new_gain = (((mid_y - pos.y) / inner_h) * 24.0).clamp(-24.0, 24.0) as f64;
            if let Some((best_idx, _)) = live
                .iter()
                .enumerate()
                .min_by(|a, b| (freq_to_u(a.1.2) - u).abs().total_cmp(&(freq_to_u(b.1.2) - u).abs()))
            {
                let (fp, gp, _, _, _, _) = live[best_idx];
                ensure_and_set_audio_param(app, "parametric_eq", fp, new_freq, true);
                ensure_and_set_audio_param(app, "parametric_eq", gp, new_gain, true);
                live[best_idx].2 = new_freq as f32;
                live[best_idx].3 = new_gain as f32;
            }
        }

        // Combined EQ response curve
        let mut sum_pts = Vec::with_capacity(42);
        for i in 0..=40 {
            let u = i as f32 / 40.0;
            let mut sum_db = 0.0f32;
            for (_, _, f, g, _, _) in &live {
                let cu = freq_to_u(*f);
                sum_db += (*g / 24.0) * (-(u - cu).powi(2) / 0.012).exp();
            }
            sum_pts.push(Pos2::new(gr.left() + 8.0 + u * inner_w, mid_y - sum_db.clamp(-1.0, 1.0) * inner_h));
        }
        p.add(egui::Shape::line(sum_pts, Stroke::new(1.8, pal::GOLD_BRIGHT)));

        for (_, _, f, g, col, num) in &live {
            let cu = freq_to_u(*f);
            let np = Pos2::new(gr.left() + 8.0 + cu * inner_w, mid_y - (*g / 24.0).clamp(-1.0, 1.0) * inner_h);
            p.circle_filled(np, 6.5, *col);
            p.text(np, egui::Align2::CENTER_CENTER, *num, egui::FontId::proportional(7.5), Color32::BLACK);
        }

        ui.horizontal_wrapped(|ui| {
            for (_, _, f, g, col, num) in &live {
                ui.label(RichText::new(format!("{num}: {:.0}Hz {:+.1}dB", f, g)).size(9.5).color(*col));
            }
            if ui.small_button("Reset EQ").clicked() {
                for (fp, gp, df, dg, _, _) in bands {
                    ensure_and_set_audio_param(app, "parametric_eq", fp, df, false);
                    ensure_and_set_audio_param(app, "parametric_eq", gp, dg, true);
                }
            }
        });
    });
}

fn show_dynamics_tab(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    studio_card(ui, "Dynamics, Limiter & DeNoise Rack", |ui| {
        let mut thresh = read_audio_param(app, "dynamics", "threshold", -18.0);
        let mut ratio = read_audio_param(app, "dynamics", "ratio", 3.0);
        let mut max_ceil = read_audio_param(app, "hard_limiter", "max", -1.0);
        let mut reverb_wet = read_audio_param(app, "studio_reverb", "wet", 20.0);
        if ui.add(egui::Slider::new(&mut thresh, -60.0..=0.0).text("Comp Threshold (dB)")).changed() {
            ensure_and_set_audio_param(app, "dynamics", "threshold", thresh, true);
        }
        if ui.add(egui::Slider::new(&mut ratio, 1.0..=20.0).text("Comp Ratio (:1)")).changed() {
            ensure_and_set_audio_param(app, "dynamics", "ratio", ratio, true);
        }
        if ui.add(egui::Slider::new(&mut max_ceil, -24.0..=0.0).text("Limiter Max (dB)")).changed() {
            ensure_and_set_audio_param(app, "hard_limiter", "max", max_ceil, true);
        }
        if ui.add(egui::Slider::new(&mut reverb_wet, 0.0..=100.0).text("Studio Reverb Wet (%)")).changed() {
            ensure_and_set_audio_param(app, "studio_reverb", "wet", reverb_wet, true);
        }
        ui.horizontal_wrapped(|ui| {
            if royal_button(ui, "Broadcast Speech Chain").clicked() {
                ensure_and_set_audio_param(app, "dynamics", "threshold", -18.0, false);
                ensure_and_set_audio_param(app, "dynamics", "ratio", 4.0, true);
                ensure_and_set_audio_param(app, "hard_limiter", "max", -1.0, false);
                app.ui.status = "Applied Broadcast Dynamics & -1 dBTP Limiter".into();
            }
            if ui.button("Split AI Stems").clicked() {
                let _ = app.session.execute("kalantra.gen.generate", json!({"modality": "Music", "operation": "StemSplit", "prompt": "4-stem audio separation", "insert": true}));
            }
        });
    });
}

fn show_meters_tab(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    studio_card(ui, "Loudness QC & ADR Recording", |ui| {
        if let Some(qc) = app.session.project.studio.qc_reports.last() {
            ui.label(RichText::new(format!("Integrated: {:.1} LUFS · True Peak: {:.1} dBTP", qc.integrated_lufs, qc.true_peak_db)).strong().color(pal::GOLD_BRIGHT));
            ui.label(RichText::new(&qc.summary).size(10.5).color(Color32::LIGHT_GRAY));
        } else {
            ui.label(RichText::new("No loudness QC report yet — click Measure LUFS below.").size(10.5).color(Color32::GRAY));
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if gold_button(ui, "Run LUFS & Peak Audit").clicked() {
                let _ = app.session.execute("kalantra.qc.run", json!({}));
            }
            let rec = app.session.voiceover.recording();
            if royal_button(ui, if rec { "■ Stop ADR Capture" } else { "● Record ADR" }).clicked() {
                let _ = super::ensure_clip_ready(app);
                let _ = crate::panels::voiceover::toggle(app, None);
            }
        });
    });
}

    // 2a. Left: Tab-switched Audio Suite (Parametric EQ Graph / Dynamics Rack / Loudness & ADR)
    let mut eq_ui = ui.new_child(egui::UiBuilder::new().max_rect(eq_r.shrink(4.0)));
    match app.ui.kalantra.audio_graph_tab.as_str() {
        "dynamics" => show_dynamics_tab(app, &mut eq_ui),
        "meters" => show_meters_tab(app, &mut eq_ui),
        _ => show_eq_tab(app, &mut eq_ui),
    }

    // 2b. Center: Program Monitor
    crate::panels::monitor::show(app, ui, prg_r, crate::panels::monitor::Which::Program);

    // 2c. Right: Interactive Audio Track Mixer (Fader Sliders, Pan, M/S)
    let mut mx_ui = ui.new_child(egui::UiBuilder::new().max_rect(mix_r.shrink(4.0)));
    studio_card(&mut mx_ui, "Audio Track Mixer (Live Channels)", |ui| {
        let track_count = app.session.active_sequence().map_or(0, |q| q.audio_tracks.len());
        ui.columns(4, |cols| {
            for (ci, name) in ["Ch 1: Dialog", "Ch 2: Music", "Ch 3: SFX", "Master Bus"].into_iter().enumerate() {
                cols[ci].vertical_centered(|ui| {
                    ui.label(RichText::new(name).strong().size(10.0).color(pal::GOLD_BRIGHT));
                    let is_master = ci == 3;
                    let strip_id = if is_master { "Mix".to_string() } else { format!("A{}", ci + 1) };
                    let has_track = is_master || ci < track_count;
                    let (muted, soloed, mut db, mut pan) = if is_master {
                        let d = app.session.active_sequence().map_or(0.0, |q| q.master_volume_db);
                        (false, false, d, 0.0)
                    } else {
                        let t = app.session.active_sequence().and_then(|q| q.audio_tracks.get(ci));
                        (t.is_some_and(|x| x.muted), t.is_some_and(|x| x.solo), t.map_or(0.0, |x| x.volume_db), t.map_or(0.0, |x| x.pan))
                    };
                    ui.horizontal(|ui| {
                        if !is_master && ui.small_button(if muted { "M●" } else { "M" }).clicked() && has_track {
                            let _ = app.session.execute("mixer.setStrip", json!({"strip": strip_id, "muted": !muted}));
                        }
                        if !is_master && ui.small_button(if soloed { "S●" } else { "S" }).clicked() && has_track {
                            let _ = app.session.execute("mixer.setStrip", json!({"strip": strip_id, "solo": !soloed}));
                        }
                    });
                    if !is_master
                        && ui.add(egui::DragValue::new(&mut pan).range(-100.0..=100.0).speed(1.0).prefix("Pan ")).changed()
                        && has_track
                    {
                        let _ = app.session.execute("mixer.setStrip", json!({"strip": strip_id, "pan": pan}));
                    }
                    let fader_h = (ui.available_height() - 28.0).clamp(44.0, 110.0);
                    ui.spacing_mut().slider_width = fader_h;
                    let sl = ui.add_enabled(has_track, egui::Slider::new(&mut db, -48.0..=6.0).vertical().show_value(false));
                    if (sl.drag_stopped() || (sl.changed() && !sl.dragged())) && has_track {
                        let _ = app.session.execute("mixer.setStrip", json!({"strip": strip_id, "volumeDb": db}));
                    }
                    ui.label(RichText::new(format!("{db:.1} dB")).size(9.5).color(if muted { Color32::GRAY } else { Color32::LIGHT_GRAY }));
                });
            }
        });
    });

    // 3. Bottom Dock (Project Bin + Timeline + Loudness Meters)
    app.dock_area(ui, bot_rect);
}
