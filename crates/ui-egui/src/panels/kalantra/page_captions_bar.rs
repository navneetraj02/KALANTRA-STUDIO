//! Page 13 — Captions & Subtitles Quick Studio Bar:
//! Add Subtitle, AI Auto-Transcribe, Multilingual Translation (`kalantra.captions.translate`),
//! SRT/VTT Import/Export, Broadcast Safe Margins toggle, Caption QC audit, and AI Voice Dub.

use egui::{Color32, RichText};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button};

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("13 · Captions & Subtitles").strong().color(pal::GOLD_BRIGHT));
        ui.separator();

        if royal_button(ui, "+ Add Caption").clicked() {
            let _ = crate::menus::invoke(app, &ctx, "captions.add", json!({"text": "New Subtitle"}));
        }
        if gold_button(ui, "Transcribe Sequence").clicked() {
            let _ = crate::menus::invoke(app, &ctx, "captions.transcribe", json!({}));
            app.show_panel(crate::dock::PanelKind::Text);
        }

        ui.separator();
        ui.label("Translate:");
        egui::ComboBox::from_id_salt("captions.translate.lang")
            .width(68.0)
            .selected_text(app.ui.kalantra.caption_translate_lang.as_str())
            .show_ui(ui, |ui| {
                for (code, name) in [
                    ("es", "es · Spanish"),
                    ("fr", "fr · French"),
                    ("de", "de · German"),
                    ("hi", "hi · Hindi"),
                    ("ja", "ja · Japanese"),
                    ("pt", "pt · Portuguese"),
                    ("ko", "ko · Korean"),
                ] {
                    ui.selectable_value(&mut app.ui.kalantra.caption_translate_lang, code.into(), name);
                }
            });
        if royal_button(ui, "Translate Captions").clicked() {
            match app.session.execute(
                "kalantra.captions.translate",
                json!({"lang": app.ui.kalantra.caption_translate_lang}),
            ) {
                Ok(r) => {
                    let count = r.get("translated").and_then(serde_json::Value::as_u64).unwrap_or(0);
                    let lang = r.get("lang").and_then(serde_json::Value::as_str).unwrap_or("");
                    app.ui.status = format!("Translated {count} caption segment(s) to {lang}");
                }
                Err(e) => app.ui.status = e.to_string(),
            }
        }

        ui.separator();
        if ui.button("Import SRT/VTT").clicked() {
            let _ = crate::menus::invoke(app, &ctx, "captions.import", json!({}));
        }
        if ui.button("Export SRT/VTT").clicked() {
            let _ = crate::menus::invoke(app, &ctx, "captions.export", json!({}));
        }
        if ui.button("Safe Margins").clicked() {
            let _ = crate::menus::invoke(app, &ctx, "view.safeMargins", json!({}));
        }
        if royal_button(ui, "Caption QC").clicked() {
            match app.session.execute("kalantra.qc.run", json!({})) {
                Ok(r) => {
                    let issues = r.get("captionIssues").and_then(serde_json::Value::as_u64).unwrap_or(0);
                    app.ui.status = if issues == 0 {
                        "Caption QC passed: 0 timing or reading-speed issues".into()
                    } else {
                        format!("Caption QC flagged {issues} issue(s) — check Deliver QC report")
                    };
                }
                Err(e) => app.ui.status = e.to_string(),
            }
        }
        if ui.button("Text-to-Speech Dub").clicked() {
            app.show_panel(crate::dock::PanelKind::TextToSpeech);
        }
        ui.label(RichText::new("Safe Zones · Burn-in · Sidecars").small().color(Color32::GRAY));
    });
}
