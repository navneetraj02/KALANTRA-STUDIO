//! Page 16 — Studio Account, Workspace, Governance & Preferences:
//! Live Profile & MFA Sessions, AI Credit Budget & Local-Only Governance synced to engine
//! (`kalantra.settings.updatePolicy`), Encrypted Credential Vault, and all 11 Engine Preference categories.

use egui::{Color32, Rect, RichText};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let mut area = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(14.0)));
    area.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("16 · Settings, Profile & AI Governance").strong().size(20.0).color(pal::GOLD_BRIGHT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if gold_button(ui, "Open Full Engine Preferences…").clicked() {
                    let _ = crate::panels::settings::open(app, "general");
                }
            });
        });
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            for (id, label) in [
                ("account", "Account & MFA"),
                ("governance", "AI Safety & Privacy"),
                ("vault", "API Keys & Vault"),
                ("engine", "All 11 Engine Categories"),
            ] {
                let active = app.ui.kalantra.settings_section == id;
                if ui
                    .selectable_label(
                        active,
                        RichText::new(label).strong().color(if active { pal::GOLD_BRIGHT } else { Color32::WHITE }),
                    )
                    .clicked()
                {
                    app.ui.kalantra.settings_section = id.into();
                }
            }
        });
        ui.add_space(8.0);

        egui::ScrollArea::vertical().id_salt("kalantra.settings.scroll").show(ui, |ui| {
            match app.ui.kalantra.settings_section.as_str() {
                "account" => show_account(app, ui),
                "governance" => show_governance(app, ui),
                "vault" => show_vault(app, ui),
                _ => show_engine_prefs(app, ui),
            }
        });
    });
}

fn show_account(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    ui.columns(2, |cols| {
        studio_card(&mut cols[0], "Operator Profile & Security", |ui| {
            ui.horizontal(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut app.ui.kalantra.profile_name);
            });
            ui.horizontal(|ui| {
                ui.label("Email:");
                ui.text_edit_singleline(&mut app.ui.kalantra.profile_email);
                let badge = if app.ui.kalantra.profile_verified { "✓ Verified" } else { "Verify" };
                if ui.small_button(badge).clicked() {
                    app.ui.kalantra.profile_verified = true;
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut app.ui.kalantra.profile_mfa, "Hardware / TOTP MFA Enabled");
                ui.label(RichText::new(format!("Plan: {}", app.ui.kalantra.profile_plan)).strong().color(pal::GOLD_BRIGHT));
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Active Sessions:").strong().color(pal::ROYAL_BLUE_BRIGHT));
            let mut revoke_idx: Option<usize> = None;
            for (i, sess) in app.ui.kalantra.active_sessions.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(sess);
                    if i > 0 && ui.small_button("Revoke").clicked() {
                        revoke_idx = Some(i);
                    }
                });
            }
            if let Some(idx) = revoke_idx {
                let removed = app.ui.kalantra.active_sessions.remove(idx);
                app.ui.status = format!("Revoked session: {removed}");
            }
        });

        studio_card(&mut cols[1], "Plan, AI Credits & Render Quota", |ui| {
            let credits_used: f64 = app.session.project.studio.gen_jobs.iter().map(|j| j.cost_credits).sum();
            let budget = app.session.project.studio.governance.monthly_budget_usd.max(1.0);
            let frac = (credits_used / budget).clamp(0.0, 1.0) as f32;
            ui.label(RichText::new(format!("AI Credits Consumed: {credits_used:.1} / {budget:.0} USD")).strong().color(Color32::WHITE));
            ui.add(egui::ProgressBar::new(frac).text(format!("{credits_used:.1} / {budget:.0}")));
            ui.add_space(6.0);
            ui.label(format!("Active Generative Jobs: {}", app.session.project.studio.gen_jobs.len()));
            ui.label(format!("Tantra Audit Events: {}", app.session.project.studio.tantra_history.len()));
            ui.label(format!("Saved Snapshots: {}", app.session.project.studio.revisions.len()));
        });
    });
}

fn show_governance(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    let mut g = app.session.project.studio.governance.clone();
    let mut dirty = false;

    ui.columns(2, |cols| {
        studio_card(&mut cols[0], "AI Compute & Consent Guardrails", |ui| {
            dirty |= ui.checkbox(&mut g.local_only_ai, "Local-Only AI Mode (blocks cloud generation requests)").changed();
            dirty |= ui.checkbox(&mut g.local_only_project, "Local-Only Project Airgap").changed();
            dirty |= ui.checkbox(&mut g.cloud_consent_granted, "Explicit Cloud Generation Consent").changed();
            dirty |= ui.checkbox(&mut g.training_opt_out, "Opt Out of Foundation Model Training").changed();
            dirty |= ui.checkbox(&mut g.face_search_consent, "Facial Recognition / Identity Search Consent").changed();
            dirty |= ui.checkbox(&mut g.voice_clone_consent, "Verified Voice Clone Consent Required").changed();
            dirty |= ui.checkbox(&mut g.c2pa_disclosure_default, "Always Embed C2PA AI Provenance Metadata").changed();
        });

        studio_card(&mut cols[1], "Tantra Execution, Budget & Security Policy", |ui| {
            ui.horizontal(|ui| {
                ui.label("Tantra Mode:");
                egui::ComboBox::from_id_salt("set.tantra.mode")
                    .selected_text(&app.ui.kalantra.tantra_mode)
                    .show_ui(ui, |ui| {
                        for m in ["Autopilot", "Copilot", "Assistant"] {
                            ui.selectable_value(&mut app.ui.kalantra.tantra_mode, m.into(), m);
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Monthly AI Budget ($):");
                dirty |= ui.add(egui::DragValue::new(&mut g.monthly_budget_usd).speed(5.0).range(1.0..=10000.0)).changed();
            });
            ui.horizontal(|ui| {
                ui.label("Autopilot Max Spend / Run ($):");
                dirty |= ui.add(egui::DragValue::new(&mut g.autopilot_spend_limit_usd).speed(1.0).range(0.0..=1000.0)).changed();
            });
            dirty |= ui.checkbox(&mut g.dry_run_default, "Default Tantra Runs to Dry-Run Simulation").changed();
            dirty |= ui.checkbox(&mut g.step_by_step_default, "Require Step-by-Step Confirmation for Risky Edits").changed();
            dirty |= ui.checkbox(&mut g.cross_project_memory, "Allow Cross-Project Tantra Style Memory").changed();
            dirty |= ui.checkbox(&mut g.encrypted_package, "Encrypt Exported Review & Archive Packages").changed();
        });
    });

    if dirty {
        app.ui.kalantra.ai_local_only = g.local_only_ai;
        app.ui.kalantra.ai_monthly_budget_usd = g.monthly_budget_usd;
        app.ui.kalantra.ai_training_consent = !g.training_opt_out;
        let _ = app.session.execute(
            "kalantra.settings.updatePolicy",
            json!({
                "localOnlyAi": g.local_only_ai,
                "localOnlyProject": g.local_only_project,
                "cloudConsent": g.cloud_consent_granted,
                "trainingOptOut": g.training_opt_out,
                "faceConsent": g.face_search_consent,
                "voiceConsent": g.voice_clone_consent,
                "c2paDefault": g.c2pa_disclosure_default,
                "dryRunDefault": g.dry_run_default,
                "stepByStep": g.step_by_step_default,
                "crossMemory": g.cross_project_memory,
                "encryptedPackage": g.encrypted_package,
                "monthlyBudget": g.monthly_budget_usd,
                "autopilotSpend": g.autopilot_spend_limit_usd,
            }),
        );
        app.ui.status = "Saved AI governance policy".into();
    }
}

fn show_vault(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    studio_card(ui, "Provider Credentials & Local Vault", |ui| {
        ui.horizontal(|ui| {
            ui.label("Active AI Provider:");
            egui::ComboBox::from_id_salt("set.vault.provider")
                .selected_text(&app.ui.kalantra.vault_provider)
                .show_ui(ui, |ui| {
                    for p in ["Gemini + OpenAI + Kalantra Studio", "OpenAI + Kalantra Studio", "Kalantra Cloud Studio", "Local Deterministic Synth", "BYOK Custom Endpoint"] {
                        ui.selectable_value(&mut app.ui.kalantra.vault_provider, p.into(), p);
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label("OpenAI Key:");
            ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.vault_key_masked).password(true).desired_width(240.0));
            if royal_button(ui, "Activate OpenAI").clicked() {
                let key = app.ui.kalantra.vault_key_masked.trim().to_string();
                app.ui.kalantra.tantra_voice_request = Some(format!("setkey:{key}"));
                app.ui.status = "Activated OpenAI credential for this studio session".into();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Gemini Key:");
            ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.gemini_key_masked).password(true).desired_width(240.0));
            if gold_button(ui, "Activate Gemini").clicked() {
                let key = app.ui.kalantra.gemini_key_masked.trim().to_string();
                app.ui.kalantra.tantra_voice_request = Some(format!("setgeminikey:{key}"));
                app.ui.status = "Activated Gemini API key for Image, Video, Music & Tantra AI".into();
            }
        });
        ui.label(RichText::new("Secrets remain local to this workspace session and never serialize into exported manifests.").small().color(Color32::GRAY));
    });
}

fn show_engine_prefs(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    studio_card(ui, "Kalantra Engine Preferences (All 11 Categories)", |ui| {
        ui.horizontal_wrapped(|ui| {
            for cat in filmcraft_engine::settings::categories() {
                if ui.button(cat.title).clicked() {
                    let _ = crate::panels::settings::open(app, cat.id);
                }
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Appearance: Midnight Royal · Obsidian #07090e · Royal Blue #2563eb · Imperial Gold #d4af37").color(pal::GOLD));
    });
}
