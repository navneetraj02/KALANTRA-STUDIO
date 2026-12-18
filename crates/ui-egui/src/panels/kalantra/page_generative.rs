//! Page 12 — Generative Media Studio (Image 8 design):
//! Multi-modality AI Creation (Image, Video, Music & 4-Stems, Speech/TTS, Generative Fill),
//! Style/Character/Wardrobe Locks, Prompt Templates, Style Chips, Real OpenAI Image hook, and C2PA Provenance.

use egui::{Color32, CornerRadius, Rect, RichText, Stroke, Vec2};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

fn operations_for(modality: &str) -> &'static [&'static str] {
    match modality {
        "Image" => &["Generate", "Variation", "Upscale", "Restyle", "Outpaint"],
        "Video" => &["Generate", "Extend", "Continue", "Reframe", "Restyle", "Variation"],
        "Music" => &["Generate", "Extend", "Remix", "StemSplit", "Adapt"],
        "Voiceover" => &["Generate", "Translate", "Dub", "Retime", "EmotionShape"],
        _ => &["ObjectRemove", "ObjectReplace", "ObjectExtend", "ObjectReconstruct", "ObjectRelight"],
    }
}

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(14.0, 10.0))));
    child.vertical(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("✦ 12 · GENERATIVE MEDIA STUDIO").strong().size(15.5).color(pal::GOLD_BRIGHT));
            ui.separator();
            for (m, lbl) in [
                ("Image", "Image"),
                ("Video", "Video"),
                ("Music", "Music & Stems"),
                ("Voiceover", "Speech"),
                ("GenerativeFill", "Generative Fill"),
            ] {
                let active = app.ui.kalantra.gen_modality == m;
                let btn = egui::Button::new(RichText::new(lbl).size(11.0).strong().color(if active { pal::GOLD_BRIGHT } else { Color32::LIGHT_GRAY }))
                    .fill(if active { Color32::from_rgba_unmultiplied(224, 169, 72, 28) } else { Color32::TRANSPARENT })
                    .corner_radius(CornerRadius::same(4));
                if ui.add(btn).clicked() {
                    app.ui.kalantra.gen_modality = m.into();
                    app.ui.kalantra.gen_operation = operations_for(m)[0].into();
                }
            }
        });
        ui.add_space(6.0);

        egui::ScrollArea::vertical().id_salt("kalantra.gen.scroll").show(ui, |ui| {
            ui.columns(2, |cols| {
                studio_card(&mut cols[0], "1. Generate, Edit & Synthesize Media", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Modality:");
                        for m in ["Image", "Video", "Music", "Voiceover", "GenerativeFill"] {
                            if ui.selectable_label(app.ui.kalantra.gen_modality == m, m).clicked() {
                                app.ui.kalantra.gen_modality = m.into();
                                app.ui.kalantra.gen_operation = operations_for(m)[0].into();
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Operation:");
                        let ops = operations_for(&app.ui.kalantra.gen_modality);
                        if !ops.contains(&app.ui.kalantra.gen_operation.as_str()) {
                            app.ui.kalantra.gen_operation = ops[0].into();
                        }
                        for &op in ops {
                            if ui.selectable_label(app.ui.kalantra.gen_operation == op, op).clicked() {
                                app.ui.kalantra.gen_operation = op.into();
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut app.ui.kalantra.gen_prompt)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .hint_text("Describe the image/video shot, music score mood, voiceover line, or region to remove/relight…"),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for tag in ["+ Cinematic", "+ Golden Hour", "+ Photorealistic", "+ 35mm Film", "+ Ultra Detail"] {
                            if ui.small_button(tag).clicked() {
                                let clean = tag.trim_start_matches("+ ");
                                if !app.ui.kalantra.gen_prompt.is_empty() {
                                    app.ui.kalantra.gen_prompt.push_str(", ");
                                }
                                app.ui.kalantra.gen_prompt.push_str(clean);
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Provider:");
                        egui::ComboBox::from_id_salt("gen.provider").selected_text(&app.ui.kalantra.gen_provider).show_ui(ui, |ui| {
                            for p in ["Gemini AI (Imagen / Veo / Audio)", "OpenAI DALL-E 3 / TTS", "Kalantra Studio Synth"] {
                                ui.selectable_value(&mut app.ui.kalantra.gen_provider, p.into(), p);
                            }
                        });
                        ui.label("Gemini Key:");
                        ui.add(
                            egui::TextEdit::singleline(&mut app.ui.kalantra.gemini_key_masked)
                                .password(true)
                                .hint_text("Gemini API key…")
                                .desired_width(140.0),
                        );
                        if ui.small_button("Save Key").clicked() && !app.ui.kalantra.gemini_key_masked.trim().is_empty() {
                            let k = app.ui.kalantra.gemini_key_masked.trim().to_string();
                            app.ui.kalantra.tantra_voice_request = Some(format!("setgeminikey:{k}"));
                            app.ui.status = "Saved Gemini API key for real Image, Video & Audio generation".into();
                        }
                        ui.label("Aspect:");
                        egui::ComboBox::from_id_salt("gen.aspect").selected_text(&app.ui.kalantra.gen_aspect).show_ui(ui, |ui| {
                            for a in ["16:9", "9:16", "1:1", "2.39:1"] {
                                ui.selectable_value(&mut app.ui.kalantra.gen_aspect, a.into(), a);
                            }
                        });
                        ui.label("Duration (s):");
                        ui.add(egui::DragValue::new(&mut app.ui.kalantra.gen_duration).range(1.0..=60.0).speed(0.5));
                    });
                    if app.ui.kalantra.gen_modality == "Music" {
                        ui.horizontal(|ui| {
                            ui.label("Tempo (BPM):");
                            ui.add(egui::DragValue::new(&mut app.ui.kalantra.gen_bpm).range(50.0..=190.0).speed(1.0));
                        });
                    } else if app.ui.kalantra.gen_modality == "Voiceover" {
                        ui.horizontal(|ui| {
                            ui.label("Emotion:");
                            egui::ComboBox::from_id_salt("gen.emotion").selected_text(&app.ui.kalantra.gen_emotion).show_ui(ui, |ui| {
                                for e in ["Neutral", "Cinematic", "Energetic", "Calm", "Dramatic"] {
                                    ui.selectable_value(&mut app.ui.kalantra.gen_emotion, e.into(), e);
                                }
                            });
                            ui.label("Language:");
                            egui::ComboBox::from_id_salt("gen.lang").selected_text(&app.ui.kalantra.gen_lang).show_ui(ui, |ui| {
                                for l in ["en", "es", "fr", "de", "hi", "ja"] {
                                    ui.selectable_value(&mut app.ui.kalantra.gen_lang, l.into(), l);
                                }
                            });
                        });
                    }
                    ui.checkbox(&mut app.ui.kalantra.gen_insert_timeline, "Insert generated asset directly at timeline playhead");
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if gold_button(ui, &format!("✦ Run {}", app.ui.kalantra.gen_operation)).clicked()
                            && !app.ui.kalantra.gen_prompt.trim().is_empty()
                        {
                            #[cfg(target_arch = "wasm32")]
                            {
                                let clean_prompt = app.ui.kalantra.gen_prompt.replace('|', " ").replace('\n', " ");
                                app.ui.kalantra.tantra_voice_request = Some(format!(
                                    "genmedia:{}|{}|{}|{:.1}|{}|{}",
                                    app.ui.kalantra.gen_modality,
                                    app.ui.kalantra.gen_operation,
                                    app.ui.kalantra.gen_aspect,
                                    app.ui.kalantra.gen_duration,
                                    if app.ui.kalantra.gen_insert_timeline { "1" } else { "0" },
                                    clean_prompt
                                ));
                                app.ui.status = format!("Generating real {} ({}) via {}…", app.ui.kalantra.gen_modality, app.ui.kalantra.gen_operation, app.ui.kalantra.gen_provider);
                            }
                            #[cfg(not(target_arch = "wasm32"))]
                            {
                                match app.session.execute(
                                    "kalantra.gen.generate",
                                    json!({
                                        "modality": app.ui.kalantra.gen_modality,
                                        "operation": app.ui.kalantra.gen_operation,
                                        "prompt": app.ui.kalantra.gen_prompt,
                                        "provider": app.ui.kalantra.gen_provider,
                                        "aspect": app.ui.kalantra.gen_aspect,
                                        "duration": app.ui.kalantra.gen_duration,
                                        "bpm": app.ui.kalantra.gen_bpm,
                                        "emotion": app.ui.kalantra.gen_emotion,
                                        "lang": app.ui.kalantra.gen_lang,
                                        "insert": app.ui.kalantra.gen_insert_timeline,
                                    }),
                                ) {
                                    Ok(res) => {
                                        let item = res.get("item").and_then(serde_json::Value::as_u64);
                                        app.ui.status = format!("{} {} completed (asset {:?})", app.ui.kalantra.gen_modality, app.ui.kalantra.gen_operation, item);
                                    }
                                    Err(e) => app.ui.status = e.to_string(),
                                }
                            }
                        }
                        ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.gen_template_name).hint_text("Save as prompt template…").desired_width(145.0));
                        if royal_button(ui, "Save Prompt Template").clicked()
                            && !app.ui.kalantra.gen_template_name.trim().is_empty()
                            && !app.ui.kalantra.gen_prompt.trim().is_empty()
                        {
                            let _ = app.session.execute(
                                "kalantra.gen.savePromptTemplate",
                                json!({
                                    "name": app.ui.kalantra.gen_template_name,
                                    "prompt": app.ui.kalantra.gen_prompt,
                                    "modality": app.ui.kalantra.gen_modality,
                                }),
                            );
                            app.ui.kalantra.gen_template_name.clear();
                        }
                    });
                });

                cols[0].add_space(8.0);
                studio_card(&mut cols[0], "2. Prompt Templates & Reference Conditioning", |ui| {
                    let templates = app.session.project.studio.prompt_templates.clone();
                    if templates.is_empty() {
                        ui.label(RichText::new("Save a reusable prompt above to pin conditioning templates here.").color(Color32::GRAY));
                    } else {
                        for tpl in &templates {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{} v{} [{}]", tpl.name, tpl.version, tpl.modality.label())).strong().color(pal::GOLD_BRIGHT));
                                if ui.small_button("Reuse").clicked() {
                                    app.ui.kalantra.gen_prompt = tpl.prompt.clone();
                                }
                            });
                        }
                    }
                });

                cols[0].add_space(8.0);
                studio_card(&mut cols[0], "3. Character, Wardrobe & Style Consistency Profiles", |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.style_name).hint_text("Profile name (e.g. Hero Jacket)").desired_width(160.0));
                        egui::ComboBox::from_id_salt("style.kind").selected_text(&app.ui.kalantra.style_kind).show_ui(ui, |ui| {
                            for k in ["Character", "Wardrobe", "VisualStyle", "BrandVoice"] {
                                ui.selectable_value(&mut app.ui.kalantra.style_kind, k.into(), k);
                            }
                        });
                        if royal_button(ui, "Define & Lock").clicked() && !app.ui.kalantra.style_name.trim().is_empty() {
                            let _ = app.session.execute(
                                "kalantra.gen.addStyleProfile",
                                json!({"name": app.ui.kalantra.style_name, "kind": app.ui.kalantra.style_kind, "notes": app.ui.kalantra.style_notes}),
                            );
                            app.ui.kalantra.style_name.clear();
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.style_notes).hint_text("Color/character/wardrobe conditioning notes…").desired_width(f32::INFINITY));
                    for sp in app.session.project.studio.style_profiles.clone() {
                        ui.horizontal(|ui| {
                            let lock_lbl = if sp.locked { "🔒 Locked" } else { "🔓 Unlocked" };
                            if ui.small_button(lock_lbl).clicked() {
                                let _ = app.session.execute("kalantra.gen.toggleStyleLock", json!({"id": sp.id}));
                            }
                            ui.label(format!("[{}] {} (weight {:.0}%)", sp.kind, sp.name, sp.weight * 100.0));
                        });
                    }
                });

                studio_card(&mut cols[1], "4. Generation History, Timeline Integration & Provenance Ledger", |ui| {
                    let jobs = app.session.project.studio.gen_jobs.clone();
                    let gov = &app.session.project.studio.governance;
                    let total_credits: f64 = jobs.iter().map(|j| j.cost_credits).sum();
                    ui.label(
                        RichText::new(format!(
                            "Jobs: {} · Spent: ${:.2} / Cap ${:.2} · Local AI: {} · C2PA Provenance: {}",
                            jobs.len(),
                            total_credits,
                            gov.monthly_budget_usd,
                            gov.local_only_ai,
                            if gov.c2pa_disclosure_default { "Verified ✓" } else { "Off" }
                        ))
                        .small()
                        .color(pal::ROYAL_BLUE_BRIGHT),
                    );
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(500.0).show(ui, |ui| {
                        if jobs.is_empty() {
                            ui.label(RichText::new("No generative jobs yet. Enter a prompt and click Run Generate on the left.").color(Color32::GRAY));
                        }
                        for j in jobs.iter().rev() {
                            egui::Frame::new()
                                .fill(pal::CHROME_BLACK)
                                .stroke(Stroke::new(1.0, Color32::from_rgb(40, 46, 58)))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new(format!("#{} · {} ({})", j.id, j.modality.label(), j.operation)).strong().color(pal::GOLD_BRIGHT));
                                        ui.label(RichText::new(&j.rights_status).size(10.5).color(if j.rights_status == "Approved" { Color32::from_rgb(100, 220, 140) } else { Color32::YELLOW }));
                                        if j.ai_disclosed {
                                            ui.label(RichText::new("C2PA").size(10.0).color(pal::ROYAL_BLUE_BRIGHT));
                                        }
                                    });
                                    ui.label(RichText::new(&j.prompt).color(Color32::WHITE));
                                    ui.label(RichText::new(&j.provenance).size(10.0).color(Color32::LIGHT_GRAY));
                                    if !j.stem_items.is_empty() {
                                        ui.label(RichText::new(format!("Generated {} stem items: {:?}", j.stem_items.len(), j.stem_items)).size(10.0).color(pal::GOLD));
                                    }
                                    ui.add_space(3.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if let Some(item) = j.output_item {
                                            if ui.small_button("Open Source").clicked() {
                                                let _ = app.session.execute("source.open", json!({"item": item}));
                                            }
                                            if ui.small_button("Insert at Playhead").clicked() {
                                                let _ = app.session.execute("kalantra.gen.timelineAction", json!({"id": j.id, "action": "insert"}));
                                            }
                                            if ui.small_button("Replace Selected").clicked() {
                                                let _ = app.session.execute("kalantra.gen.timelineAction", json!({"id": j.id, "action": "replace"}));
                                            }
                                        }
                                        if ui.small_button("Variation").clicked() {
                                            let _ = app.session.execute(
                                                "kalantra.gen.generate",
                                                json!({"modality": match j.modality {
                                                    filmcraft_project::kalantra::GenModality::Video => "Video",
                                                    filmcraft_project::kalantra::GenModality::Music => "Music",
                                                    filmcraft_project::kalantra::GenModality::Voiceover => "Voiceover",
                                                    filmcraft_project::kalantra::GenModality::GenerativeFill => "GenerativeFill",
                                                    filmcraft_project::kalantra::GenModality::Image => "Image",
                                                }, "operation": "Variation", "prompt": j.prompt, "parentJob": j.id, "insert": false}),
                                            );
                                        }
                                        let next_rights = if j.rights_status == "Approved" { "Restricted" } else { "Approved" };
                                        if ui.small_button(if j.rights_status == "Approved" { "Restrict" } else { "Approve" }).clicked() {
                                            let _ = app.session.execute("kalantra.gen.governJob", json!({"id": j.id, "rights": next_rights}));
                                        }
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
                });
            });
        });
    });
}
