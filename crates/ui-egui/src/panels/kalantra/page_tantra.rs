//! Page 14 — Tantra JARVIS AI Command & Voice Center (Matches Image 9 1-to-1):
//! - Top bar with `14 · TANTRA JARVIS AI COMMAND & VOICE CENTER` + `Mode: [Assistant | Copilot | Autopilot]`
//! - Left: Live Program Monitor + Semantic Project Context + Continuity Analysis + Project Memory
//! - Right: Conversational Chat Timeline (right user bubbles, left JARVIS response & verified execution
//!   cards with Rollback), Live Voice Call toggle, Dry-Run, Undo/Redo, OpenAI key status/connect,
//!   Quick Action Chips, and rounded prompt bar with Mic STT + Voice Call + Gold Send button.

use egui::{Color32, CornerRadius, Rect, RichText, Stroke, Vec2};
use serde_json::json;

use crate::FilmcraftApp;
use crate::appearance::kalantra_palette as pal;

use super::{gold_button, royal_button, studio_card};

const QUICK_INTENTS: [(&str, &str); 8] = [
    ("Open VFX", "Go to VFX page and enable green screen"),
    ("Crop 9:16", "Crop clip 9:16"),
    ("Split at Playhead", "Split active track at playhead"),
    ("Warm Grade", "Apply warm cinematic color grade"),
    ("Gen AI Image", "Generate a stunning Alpine mountain background plate"),
    ("Gen AI Music", "Generate upbeat cinematic background music"),
    ("Translate Hindi", "Translate captions to Hindi"),
    ("Run QC Audit", "Run automated black frame, loudness and caption QC check"),
];

pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let hdr_h = 36.0;
    let hdr_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), hdr_h));
    let body_rect = Rect::from_min_max(egui::pos2(rect.left(), hdr_rect.bottom()), rect.max);

    // Top Studio Header Bar matching Image 9
    ui.painter().rect_filled(hdr_rect, CornerRadius::ZERO, pal::CHROME_BLACK);
    ui.painter().line_segment(
        [egui::pos2(hdr_rect.left(), hdr_rect.bottom()), egui::pos2(hdr_rect.right(), hdr_rect.bottom())],
        Stroke::new(1.0, pal::BORDER_ROYAL),
    );
    let mut hdr_ui = ui.new_child(egui::UiBuilder::new().max_rect(hdr_rect.shrink2(Vec2::new(12.0, 4.0))));
    hdr_ui.horizontal_centered(|ui| {
        ui.label(RichText::new("✦ 14 · TANTRA JARVIS AI COMMAND & VOICE CENTER").strong().size(13.0).color(Color32::WHITE));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for mode in ["Autopilot", "Copilot", "Assistant"] {
                let active = app.ui.kalantra.tantra_mode == mode;
                let btn = egui::Button::new(RichText::new(mode).size(11.0).strong().color(if active { pal::OBSIDIAN_BG } else { Color32::WHITE }))
                    .fill(if active { pal::ROYAL_BLUE_BRIGHT } else { Color32::from_rgb(26, 30, 40) })
                    .corner_radius(CornerRadius::same(4));
                if ui.add(btn).clicked() {
                    app.ui.kalantra.tantra_mode = mode.into();
                }
            }
            ui.label(RichText::new("Mode:").size(11.0).color(Color32::GRAY));
        });
    });

    let left_w = (body_rect.width() * 0.34).clamp(285.0, 440.0);
    let left_rect = Rect::from_min_size(body_rect.min, Vec2::new(left_w, body_rect.height()));
    let right_rect = Rect::from_min_max(egui::pos2(left_rect.right(), body_rect.top()), body_rect.max);

    // Left Column: Program Monitor + Context + Continuity + Memory
    let mon_h = (left_rect.height() * 0.42).max(165.0);
    let mon_rect = Rect::from_min_size(left_rect.min, Vec2::new(left_rect.width(), mon_h));
    let ctx_rect = Rect::from_min_max(egui::pos2(left_rect.left(), mon_rect.bottom()), left_rect.max);

    if app.project_open() {
        crate::panels::monitor::show(app, ui, mon_rect, crate::panels::monitor::Which::Program);
    } else {
        let mut no_proj = ui.new_child(egui::UiBuilder::new().max_rect(mon_rect.shrink(10.0)));
        studio_card(&mut no_proj, "Program Monitor", |ui| {
            ui.label(RichText::new("Ready — Tantra will initialize your timeline automatically on your first command.").color(Color32::GRAY));
        });
    }

    let mut ctx_ui = ui.new_child(egui::UiBuilder::new().max_rect(ctx_rect.shrink(8.0)));
    egui::ScrollArea::vertical().id_salt("kalantra.tantra.left").show(&mut ctx_ui, |ui| {
        studio_card(ui, "Semantic Project Context & Governance", |ui| {
            let seq_name = app
                .session
                .state
                .active_sequence
                .and_then(|id| app.session.project.item(id))
                .map_or("None", |it| it.name.as_str());
            let clip_count: usize = app
                .session
                .active_sequence()
                .map_or(0, |q| q.video_tracks.iter().map(|t| t.items.len()).sum::<usize>());
            let sel: Vec<u64> = app.session.state.selection.iter().map(|c| c.0).collect();
            ui.label(format!("Project: {} · Active: {seq_name} ({clip_count} clips)", app.session.project.name));
            ui.label(
                RichText::new(format!("Selection: {sel:?} · Media Assets: {}", app.session.project.items.len()))
                    .size(11.0)
                    .color(pal::ROYAL_BLUE_BRIGHT),
            );
            ui.label(
                RichText::new(format!(
                    "Mode: {} · Dry-Run: {} · Cap: ${:.0} / {}s",
                    app.ui.kalantra.tantra_mode,
                    if app.ui.kalantra.tantra_dry_run { "On" } else { "Off" },
                    app.session.project.studio.governance.autopilot_spend_limit_usd,
                    app.session.project.studio.governance.autopilot_time_limit_sec
                ))
                .size(10.5)
                .color(Color32::GRAY),
            );
        });
        ui.add_space(6.0);

        studio_card(ui, "Cinematography & Continuity Intelligence", |ui| {
            if royal_button(ui, "Analyze Pacing, Gaps & Continuity").clicked() {
                let _ = super::ensure_clip_ready(app);
                if let Ok(r) = app.session.execute("kalantra.tantra.analyzeContinuity", json!({})) {
                    app.ui.kalantra.tantra_continuity_summary =
                        r.get("summary").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
                    app.ui.kalantra.tantra_continuity_items = r
                        .get("findings")
                        .and_then(serde_json::Value::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.get("detail").and_then(serde_json::Value::as_str).or_else(|| x.as_str()).map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default();
                }
            }
            if !app.ui.kalantra.tantra_continuity_summary.is_empty() {
                ui.label(RichText::new(&app.ui.kalantra.tantra_continuity_summary).size(11.0).color(pal::GOLD));
                for f in &app.ui.kalantra.tantra_continuity_items {
                    ui.label(RichText::new(f).size(10.5).color(Color32::LIGHT_GRAY));
                }
            }
        });
        ui.add_space(6.0);

        studio_card(ui, "Project-Scoped Memory", |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.tantra_mem_key).hint_text("Key").desired_width(60.0));
                ui.add(egui::TextEdit::singleline(&mut app.ui.kalantra.tantra_mem_note).hint_text("Preference or rule…").desired_width(120.0));
                if ui.button("Remember").clicked() && !app.ui.kalantra.tantra_mem_note.trim().is_empty() {
                    let _ = app.session.execute(
                        "kalantra.tantra.remember",
                        json!({"key": app.ui.kalantra.tantra_mem_key, "note": app.ui.kalantra.tantra_mem_note}),
                    );
                    app.ui.kalantra.tantra_mem_key.clear();
                    app.ui.kalantra.tantra_mem_note.clear();
                }
                if ui.button("Purge All").clicked() {
                    let _ = app.session.execute("kalantra.tantra.forgetMemory", json!({}));
                }
            });
            for mem in app.session.project.studio.tantra_memory.clone() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("[{}] {}", mem.key, mem.note)).size(10.5));
                    if ui.small_button("Forget").clicked() {
                        let _ = app.session.execute("kalantra.tantra.forgetMemory", json!({"id": mem.id}));
                    }
                });
            }
        });
    });

    // Right Column: Conversational Tantra JARVIS Panel matching Image 9
    let mut right_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect.shrink(10.0)));
    right_ui.vertical(|ui| {
        // Header Row + OpenAI Cloud Key Activation
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("✦ Tantra AI").strong().size(15.5).color(pal::GOLD_BRIGHT));
            ui.add_space(6.0);
            let key_box = egui::TextEdit::singleline(&mut app.ui.kalantra.vault_key_masked)
                .password(true)
                .hint_text(if has_desktop_env_key() { "API Key active (or override)…" } else { "OpenAI sk-…" })
                .desired_width(135.0);
            ui.add(key_box);
            if gold_button(ui, "OpenAI").clicked() && !app.ui.kalantra.vault_key_masked.trim().is_empty() {
                let k = app.ui.kalantra.vault_key_masked.trim().to_string();
                app.ui.kalantra.tantra_voice_request = Some(format!("setkey:{k}"));
                app.ui.status = "Connected OpenAI for Tantra AI & Voice".into();
            }
            let gem_box = egui::TextEdit::singleline(&mut app.ui.kalantra.gemini_key_masked)
                .password(true)
                .hint_text(if has_desktop_gemini_key() { "GEMINI_API_KEY active…" } else { "Gemini API key…" })
                .desired_width(145.0);
            ui.add(gem_box);
            if royal_button(ui, "Gemini").clicked() && !app.ui.kalantra.gemini_key_masked.trim().is_empty() {
                let k = app.ui.kalantra.gemini_key_masked.trim().to_string();
                app.ui.kalantra.tantra_voice_request = Some(format!("setgeminikey:{k}"));
                app.ui.status = "Connected Gemini API key for Tantra AI & Media Gen".into();
            }
            if !app.ui.kalantra.vault_key_masked.trim().is_empty() || !app.ui.kalantra.gemini_key_masked.trim().is_empty() || has_desktop_env_key() || has_desktop_gemini_key() {
                ui.label(RichText::new("AI ✓").small().color(Color32::from_rgb(100, 220, 140)));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("↷ Redo").clicked() {
                    let _ = app.session.execute("edit.redo", json!({}));
                }
                if ui.button("↶ Undo").clicked() {
                    let _ = app.session.execute("edit.undo", json!({}));
                }
                ui.checkbox(&mut app.ui.kalantra.tantra_dry_run, "Dry-Run");
                let call_lbl = if app.ui.kalantra.tantra_call_active { "📞 Live Call ●" } else { "📞 Live Voice Call" };
                if royal_button(ui, call_lbl).clicked() {
                    app.ui.kalantra.tantra_call_active = !app.ui.kalantra.tantra_call_active;
                    app.ui.kalantra.tantra_voice_request = Some(if app.ui.kalantra.tantra_call_active { "call".into() } else { "stop".into() });
                }
            });
        });
        ui.add_space(4.0);

        // Chat Feed Container
        let bottom_dock_h = 112.0;
        let chat_h = (ui.available_height() - bottom_dock_h).max(160.0);
        egui::Frame::new()
            .fill(pal::PANEL_BLACK)
            .stroke(Stroke::new(1.0, Color32::from_rgb(38, 43, 54)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_height(chat_h);
                egui::ScrollArea::vertical().id_salt("kalantra.tantra.chat").stick_to_bottom(true).max_height(chat_h - 14.0).show(ui, |ui| {
                    let entries = app.session.project.studio.tantra_history.clone();
                    if entries.is_empty() && !app.ui.kalantra.tantra_thinking {
                        ui.vertical_centered(|ui| {
                            ui.add_space(28.0);
                            ui.label(RichText::new("✦ Tantra AI is online and ready").strong().size(15.0).color(pal::GOLD_BRIGHT));
                            ui.add_space(4.0);
                            ui.label(RichText::new("Ask me any question about your project or tell me what to edit — trim, cut, split, color grade, VFX green screen, audio, titles, or export.").color(Color32::GRAY));
                        });
                    }
                    for entry in &entries {
                        render_chat_entry(app, ui, entry);
                    }
                    if app.ui.kalantra.tantra_thinking {
                        ui.label(RichText::new("✦ Tantra is thinking…").italics().color(pal::GOLD_BRIGHT));
                    }
                });
            });

        ui.add_space(6.0);

        // Quick Action Chips
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            for (label, prompt) in QUICK_INTENTS {
                if ui.small_button(label).clicked() {
                    app.ui.kalantra.tantra_prompt = prompt.into();
                    dispatch_prompt(app, &ctx);
                }
            }
        });

        ui.add_space(4.0);

        // Bottom Rounded Floating Pill Prompt Bar (Mic + Live Wave + Send Gold Arrow)
        egui::Frame::new()
            .fill(Color32::from_rgb(18, 21, 28))
            .stroke(Stroke::new(1.0, Color32::from_rgb(46, 52, 66)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let input_w = (ui.available_width() - 122.0).max(160.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut app.ui.kalantra.tantra_prompt)
                            .hint_text("Ask Tantra anything or command an edit (trim, cut, add, color, VFX)…")
                            .frame(egui::Frame::NONE)
                            .desired_width(input_w),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if enter && !app.ui.kalantra.tantra_prompt.trim().is_empty() {
                        dispatch_prompt(app, &ctx);
                    }
                    let mic_col = if app.ui.kalantra.tantra_voice_listening { pal::GOLD_BRIGHT } else { Color32::WHITE };
                    if ui.button(RichText::new("🎙").color(mic_col)).on_hover_text("Mic Speech-to-Text").clicked() {
                        app.ui.kalantra.tantra_voice_listening = !app.ui.kalantra.tantra_voice_listening;
                        app.ui.kalantra.tantra_voice_request = Some(if app.ui.kalantra.tantra_voice_listening { "mic".into() } else { "stop".into() });
                    }
                    let wave_col = if app.ui.kalantra.tantra_call_active { pal::GOLD_BRIGHT } else { pal::ROYAL_BLUE_BRIGHT };
                    if ui.button(RichText::new("🎧").color(wave_col)).on_hover_text("Toggle Live Tantra Voice Call").clicked() {
                        app.ui.kalantra.tantra_call_active = !app.ui.kalantra.tantra_call_active;
                        app.ui.kalantra.tantra_voice_request = Some(if app.ui.kalantra.tantra_call_active { "call".into() } else { "stop".into() });
                    }
                    if gold_button(ui, "➤").on_hover_text("Send to Tantra AI").clicked()
                        && !app.ui.kalantra.tantra_prompt.trim().is_empty()
                    {
                        dispatch_prompt(app, &ctx);
                    }
                });
            });
    });
}

fn render_chat_entry(app: &mut FilmcraftApp, ui: &mut egui::Ui, entry: &filmcraft_project::kalantra::TantraAuditEntry) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
        egui::Frame::new()
            .fill(Color32::from_rgb(42, 36, 26))
            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(212, 168, 83, 90)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(12, 7))
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width() * 0.72);
                ui.add(egui::Label::new(RichText::new(&entry.prompt).color(Color32::WHITE)).wrap());
            });
    });
    ui.add_space(5.0);

    let is_qa = entry.commands_executed.is_empty() && entry.intent == "Tantra Assistant";
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("✦ Tantra AI").strong().size(12.0).color(pal::GOLD_BRIGHT));
            if !is_qa {
                let status_col = if entry.rolled_back {
                    Color32::LIGHT_RED
                } else if entry.verified {
                    Color32::from_rgb(100, 220, 140)
                } else {
                    pal::GOLD_BRIGHT
                };
                ui.label(
                    RichText::new(if entry.rolled_back {
                        "· Rolled back"
                    } else if entry.verified {
                        "· Applied"
                    } else {
                        "· Planned"
                    })
                    .size(10.5)
                    .color(status_col),
                );
            }
        });
        ui.add(egui::Label::new(RichText::new(&entry.summary).color(Color32::from_rgb(228, 232, 240))).wrap());
        if !entry.commands_executed.is_empty() {
            egui::Frame::new()
                .fill(Color32::from_rgb(18, 22, 30))
                .stroke(Stroke::new(1.0, Color32::from_rgb(42, 48, 60)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("✓ {} · {}", entry.intent, entry.commands_executed.join(", ")))
                                .size(11.0)
                                .color(Color32::from_rgb(130, 230, 160)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !entry.rolled_back && ui.small_button("Rollback").clicked() {
                                let _ = app.session.execute("kalantra.tantra.rollback", json!({"id": entry.id}));
                            }
                        });
                    });
                });
        }
    });
    ui.add_space(10.0);
}

fn has_desktop_env_key() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::var("OPENAI_API_KEY").is_ok_and(|k| !k.trim().is_empty())
    }
    #[cfg(target_arch = "wasm32")]
    {
        false
    }
}

fn has_desktop_gemini_key() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::var("GEMINI_API_KEY").is_ok_and(|k| !k.trim().is_empty())
    }
    #[cfg(target_arch = "wasm32")]
    {
        false
    }
}

pub(crate) fn submit_prompt(app: &mut FilmcraftApp, ctx: &egui::Context, prompt: String) {
    app.ui.kalantra.tantra_prompt = prompt;
    dispatch_prompt(app, ctx);
}

fn dispatch_prompt(app: &mut FilmcraftApp, ctx: &egui::Context) {
    let prompt = app.ui.kalantra.tantra_prompt.trim().to_string();
    if prompt.is_empty() {
        return;
    }
    app.ui.kalantra.tantra_prompt.clear();

    #[cfg(target_arch = "wasm32")]
    {
        let _ = ctx;
        if app.ui.kalantra.tantra_dry_run {
            execute_prompt_local(app, &prompt);
        } else {
            app.ui.kalantra.tantra_voice_request = Some(format!("prompt:{prompt}"));
            app.ui.status = format!("Tantra AI processing: {prompt}");
        }
        return;
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        if !app.ui.kalantra.tantra_dry_run {
            if let Some(gem_key) = desktop_gemini_key(app) {
                start_desktop_ai(app, ctx, prompt, gem_key, true);
                return;
            }
            if let Some(api_key) = desktop_openai_key(app) {
                start_desktop_ai(app, ctx, prompt, api_key, false);
                return;
            }
        }
        execute_prompt_local(app, &prompt);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn desktop_openai_key(app: &FilmcraftApp) -> Option<String> {
    let k = app.ui.kalantra.vault_key_masked.trim();
    if !k.is_empty() {
        return Some(k.to_string());
    }
    std::env::var("OPENAI_API_KEY").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

#[cfg(not(target_arch = "wasm32"))]
fn desktop_gemini_key(app: &FilmcraftApp) -> Option<String> {
    let k = app.ui.kalantra.gemini_key_masked.trim();
    if !k.is_empty() {
        return Some(k.to_string());
    }
    std::env::var("GEMINI_API_KEY").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

#[cfg(not(target_arch = "wasm32"))]
struct DesktopAiJob {
    prompt: String,
    result: std::result::Result<serde_json::Value, String>,
}

#[cfg(not(target_arch = "wasm32"))]
static DESKTOP_AI_QUEUE: std::sync::Mutex<Vec<DesktopAiJob>> = std::sync::Mutex::new(Vec::new());

#[cfg(not(target_arch = "wasm32"))]
fn start_desktop_ai(app: &mut FilmcraftApp, ctx: &egui::Context, prompt: String, api_key: String, use_gemini: bool) {
    let context = app.session.execute("kalantra.tantra.context", json!({})).unwrap_or_default();
    let sys = desktop_system_prompt(&context);
    let mut history: Vec<(String, String)> = Vec::new();
    for entry in app.session.project.studio.tantra_history.iter().rev().take(4).collect::<Vec<_>>().into_iter().rev() {
        history.push((entry.prompt.clone(), entry.summary.clone()));
    }

    app.ui.kalantra.tantra_thinking = true;
    app.ui.status = if use_gemini { "Tantra AI (Gemini) thinking…".into() } else { "Tantra AI (GPT-4o) thinking…".into() };
    let wake = ctx.clone();
    std::thread::spawn(move || {
        let res = if use_gemini {
            call_gemini_desktop(&api_key, &sys, &history, &prompt)
        } else {
            let mut messages = vec![json!({"role": "system", "content": sys})];
            for (u, a) in history {
                messages.push(json!({"role": "user", "content": u}));
                messages.push(json!({"role": "assistant", "content": a}));
            }
            messages.push(json!({"role": "user", "content": prompt.clone()}));
            call_openai_desktop(&api_key, &messages)
        };
        if let Ok(mut q) = DESKTOP_AI_QUEUE.lock() {
            q.push(DesktopAiJob { prompt, result: res });
        }
        wake.request_repaint();
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn desktop_system_prompt(context: &serde_json::Value) -> String {
    [
        "You are Tantra, an advanced, friendly, highly capable AI video editing assistant and co-director inside Kalantra Studio (16 pages: Home, Project, Media, Review, Edit, Effects, Color, Audio, Vfx, Motion, Script, Generative, Captions, Tantra, Export, Settings).".to_string(),
        "CORE BEHAVIOR:".into(),
        "1. If the user asks a QUESTION, wants advice, asks about their project/timeline, or greets you: answer warmly, clearly, and helpfully in natural prose in `reply` and set `steps` to `[]`.".into(),
        "2. If the user asks to EDIT the video or control the app: NEVER say 'I will do that' without executing! Immediately populate the `steps` array to execute the edit right now, and write `reply` in past tense summarizing what was actually executed.".into(),
        "3. NEVER pass a Sequence ID in `timeline.place` or `kalantra.timeline.addMedia` `item`! Use `kalantra.timeline.addMedia` with `{\"query\":\"blank\",\"durationSeconds\":10}` for blank/black video or an ID strictly from `context.media`.".into(),
        format!("Live project context JSON: {context}"),
        r#"Return strict JSON ONLY: {"reply":"Natural conversational response","intent":"Short Title","steps":[{"kind":"engine"|"menu"|"control","cmd":"...","params":{...}}]}."#.into(),
        "Supported engine cmds (kind=\"engine\"):".into(),
        r#"- kalantra.ui.navigate {"page":"Home|Project|Media|Review|Edit|Effects|Color|Audio|Vfx|Motion|Script|Generative|Captions|Tantra|Export|Settings","tab":"chroma|nodes|wheels|curves|hsl|looks|screenplay|storyboard|eq|dynamics|meters"?}"#.into(),
        r#"- kalantra.clip.trim {"clip":id?,"edge":"in|out","trimSeconds":f64?,"deltaSeconds":f64?,"targetDurationSeconds":f64?,"toPlayhead":bool?,"ripple":bool?}"#.into(),
        r#"- kalantra.clip.move {"clip":id?,"timeSeconds":f64?,"deltaSeconds":f64?,"track":"V1|V2|A1|new"?,"insert":bool?}"#.into(),
        r#"- kalantra.timeline.cutRange {"startSeconds":f64,"endSeconds":f64,"ripple":bool?}"#.into(),
        r#"- kalantra.timeline.addMedia {"item":id?,"query":str?,"durationSeconds":f64?,"timeSeconds":f64?,"track":"V1|V2|A1"?,"insert":bool?}"#.into(),
        r#"- sequence.addEdit {} | sequence.addEditAllTracks {} | timeline.delete {"clips":[id]?,"ripple":bool?} | sequence.closeGap {} | edit.undo {} | edit.redo {}"#.into(),
        r#"- clip.speedDuration {"clips":[id]?,"speed":percent,"reverse":bool?,"ripple":bool?} | clip.enable {"clips":[id]?} | clip.rename {"clip":id?,"name":str}"#.into(),
        r#"- playhead.set {"seconds":f64} | playhead.start {} | playhead.end {} | markers.add {"name":str,"target":"program"}"#.into(),
        r#"- kalantra.clip.crop {"clip":id?,"left":0..45,"top":0..45,"right":0..45,"bottom":0..45,"zoom":true} | kalantra.clip.transform {"clip":id?,"scale":f64,"rotation":f64,"opacity":0..100,"speed":f64}"#.into(),
        r#"- kalantra.color.setParams {"clip":id?,"exposure":-5..5,"contrast":-100..100,"temperature":-100..100,"tint":-100..100,"saturation":0..200,"highlights":-100..100,"shadows":-100..100,"vignette":-5..5,"look":0..8}"#.into(),
        r#"- kalantra.vfx.applyChromaKey {"clip":id?,"color":[r,g,b,1],"tolerance":0..100,"soften":0..100,"choke":0..100,"output":0|1|2}"#.into(),
        r#"- kalantra.audio.setMix {"clip":id?,"eq":bool,"compressor":bool,"limiter":bool,"denoise":bool,"reverb":bool,"gainDb":f64,"unmute":bool?}"#.into(),
        r#"- effects.apply {"clips":[id]?,"effect":"cross_dissolve|dip_to_black|dip_to_white|wipe|push|gaussian_blur|edge_glow|rgb_split|film_grain|lens_flare|mirror|twirl|wave_warp|sharpen|black_white|warp_stabilizer"}"#.into(),
        r#"- sequence.applyVideoTransition {"clip":id?,"effect":"cross_dissolve|dip_to_black|dip_to_white|wipe|push","edge":"in|out","frames":i64?}"#.into(),
        r#"- graphics.newShape {"shape":"rectangle|ellipse|polygon","sides":3..8,"seconds":5} | graphics.newText {"text":"..."}"#.into(),
        r#"- kalantra.gen.generate {"modality":"Image|Video|Music|Voiceover","operation":"Generate|StemSplit|Upscale","prompt":"...","duration":f64?,"insert":true}"#.into(),
        r#"- kalantra.captions.translate {"lang":"es|fr|de|hi|ja|pt|ko"} | captions.add {"text":"..."} | kalantra.qc.run {} | kalantra.export.buildVersions {} | kalantra.snapshot.create {"label":"..."}"#.into(),
        r#"- control kind: cmd="ui.playback" {"action":"play|stop|toggle"}"#.into(),
        r#"- menu kind: cmd="view.zoomIn|view.zoomOut|view.zoomToSequence|file.import|file.newProject""#.into(),
    ]
    .join("\n")
}

#[cfg(not(target_arch = "wasm32"))]
fn call_gemini_desktop(api_key: &str, sys: &str, history: &[(String, String)], prompt: &str) -> std::result::Result<serde_json::Value, String> {
    let mut contents = Vec::new();
    for (u, a) in history {
        contents.push(json!({"role": "user", "parts": [{"text": u}]}));
        contents.push(json!({"role": "model", "parts": [{"text": a}]}));
    }
    contents.push(json!({"role": "user", "parts": [{"text": prompt}]}));
    let payload = json!({
        "systemInstruction": {"parts": [{"text": sys}]},
        "contents": contents,
        "generationConfig": {"responseMimeType": "application/json", "temperature": 0.2}
    });
    let body = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let body_path = std::env::temp_dir().join(format!("kalantra_gem_req_{}_{ts}.json", std::process::id()));
    std::fs::write(&body_path, &body).map_err(|e| e.to_string())?;
    let cfg = format!("header = \"x-goog-api-key: {api_key}\"\nheader = \"Content-Type: application/json\"\n");
    let mut child = std::process::Command::new("curl")
        .args(["-sS", "-X", "POST", "-K", "-", "--data-binary"])
        .arg(format!("@{}", body_path.display()))
        .arg("https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            let _ = std::fs::remove_file(&body_path);
            format!("curl error: {e}")
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write as _;
        let _ = stdin.write_all(cfg.as_bytes());
    }
    let out = child.wait_with_output();
    let _ = std::fs::remove_file(&body_path);
    let out = out.map_err(|e| format!("curl wait failed: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let root: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid Gemini JSON: {e}"))?;
    if let Some(msg) = root.pointer("/error/message").and_then(serde_json::Value::as_str) {
        return Err(msg.to_string());
    }
    let content = root
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "empty Gemini response".to_string())?;
    let clean_json = content.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
    serde_json::from_str(clean_json).map_err(|e| format!("Gemini JSON parse error: {e}"))
}

#[cfg(not(target_arch = "wasm32"))]
fn call_openai_desktop(api_key: &str, messages: &[serde_json::Value]) -> std::result::Result<serde_json::Value, String> {
    let payload = json!({
        "model": "gpt-4o-mini",
        "response_format": {"type": "json_object"},
        "temperature": 0.25,
        "messages": messages,
    });
    let body = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    call_openai_desktop_curl(api_key, &body)
}

#[cfg(not(target_arch = "wasm32"))]
fn call_openai_desktop_curl(api_key: &str, body: &[u8]) -> std::result::Result<serde_json::Value, String> {
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let body_path = std::env::temp_dir().join(format!("kalantra_ai_req_{}_{ts}.json", std::process::id()));
    std::fs::write(&body_path, body).map_err(|e| e.to_string())?;
    let cfg = format!("header = \"Authorization: Bearer {api_key}\"\nheader = \"Content-Type: application/json\"\n");
    let mut child = std::process::Command::new("curl")
        .args(["-sS", "-X", "POST", "-K", "-", "--data-binary"])
        .arg(format!("@{}", body_path.display()))
        .arg("https://api.openai.com/v1/chat/completions")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            let _ = std::fs::remove_file(&body_path);
            format!("curl error: {e}")
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write as _;
        let _ = stdin.write_all(cfg.as_bytes());
    }
    let out = child.wait_with_output();
    let _ = std::fs::remove_file(&body_path);
    let out = out.map_err(|e| format!("curl wait failed: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let root: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid OpenAI JSON: {e}"))?;
    if let Some(msg) = root.pointer("/error/message").and_then(serde_json::Value::as_str) {
        return Err(msg.to_string());
    }
    let content = root
        .pointer("/choices/0/message/content")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "empty OpenAI response".to_string())?;
    serde_json::from_str(content).map_err(|e| format!("AI JSON parse error: {e}"))
}

pub(crate) fn poll_async(app: &mut FilmcraftApp, ctx: &egui::Context) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let jobs: Vec<DesktopAiJob> = if let Ok(mut q) = DESKTOP_AI_QUEUE.lock() {
            std::mem::take(&mut *q)
        } else {
            Vec::new()
        };
        if jobs.is_empty() {
            if app.ui.kalantra.tantra_thinking {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
            return;
        }
        app.ui.kalantra.tantra_thinking = false;
        for job in jobs {
            match job.result {
                Ok(plan) => apply_desktop_ai_plan(app, ctx, &job.prompt, &plan),
                Err(err) => {
                    execute_prompt_local(app, &job.prompt);
                    app.ui.status = format!("Offline fallback ({err})");
                }
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (app, ctx);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn apply_desktop_ai_plan(app: &mut FilmcraftApp, ctx: &egui::Context, prompt: &str, plan: &serde_json::Value) {
    let steps = plan.get("steps").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
    let mut ran = Vec::new();
    let mut errs = Vec::new();
    for st in &steps {
        let Some(cmd) = st.get("cmd").and_then(serde_json::Value::as_str) else { continue };
        let kind = st.get("kind").and_then(serde_json::Value::as_str).unwrap_or("engine");
        let params = st.get("params").cloned().unwrap_or_else(|| json!({}));
        let res = match kind {
            "menu" => crate::menus::invoke(app, ctx, cmd, params).map(|_| json!({})),
            "control" => {
                let act = params.get("action").and_then(serde_json::Value::as_str).unwrap_or("toggle");
                match act {
                    "play" => app.play(1.0),
                    "stop" => app.stop(),
                    _ => app.toggle_play(1.0),
                }
                Ok(json!({}))
            }
            _ => app.session.execute(cmd, params).map_err(|e| e.to_string()),
        };
        match res {
            Ok(_) => ran.push(cmd.to_string()),
            Err(e) => errs.push(format!("{cmd}: {e}")),
        }
    }
    let reply = plan
        .get("reply")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| if ran.is_empty() { "How can I help with your edit?".into() } else { format!("Done: {}", ran.join(", ")) });
    let final_reply = if errs.is_empty() { reply.clone() } else { format!("{reply} (Note: {})", errs.join("; ")) };
    let intent = plan
        .get("intent")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(if ran.is_empty() { "Tantra Assistant" } else { "Tantra AI Edit" });
    let _ = app.session.execute(
        "kalantra.tantra.chatRecord",
        json!({
            "prompt": prompt,
            "reply": final_reply,
            "intent": intent,
            "commands": ran,
            "verified": errs.is_empty(),
        }),
    );
    app.ui.status = final_reply;
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn execute_prompt_local(app: &mut FilmcraftApp, prompt: &str) {
    match app.session.execute(
        "kalantra.tantra.execute",
        json!({"prompt": prompt, "mode": app.ui.kalantra.tantra_mode, "dryRun": app.ui.kalantra.tantra_dry_run}),
    ) {
        Ok(res) => {
            app.ui.status = res
                .get("reply")
                .or_else(|| res.get("summary"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Completed")
                .to_string();
        }
        Err(e) => {
            app.ui.status = e.to_string();
        }
    }
}
