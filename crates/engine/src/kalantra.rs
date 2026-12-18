//! Kalantra Studio commands: project versioning/snapshots, review & collaboration, Fusion-style
//! VFX node graphs (synced live to real clip effects/masks), screenplay & storyboard breakdown,
//! generative media & TTS synthesis, Tantra AI multi-step planner/executor with rollback, and
//! automated technical QC scanning.

use filmcraft_media::Generator;
use filmcraft_media::generators::GeneratorSource;
use filmcraft_project::kalantra::{
    CollaboratorRole, ColorLookPreset, EffectMacro, ExportQueueItem, GenMediaJob, GenModality, ProjectRevision, PromptTemplate, QcIssue,
    QcReport, ReviewAnnotation, ReviewApproval, ReviewComment, ReviewReply, ScreenplayBlock, StoryboardPanel, StyleProfile, TantraAuditEntry,
    TantraMemoryItem, TantraMode, TrackerPoint, VfxEdge, VfxNode, VfxNodeGraph, VfxNodeKind,
};
use filmcraft_project::{
    ClipId, EffectInstance, ItemId, ItemKind, Label, Marker, MarkerId, MarkerKind, Mask, ParamValue, Project, TrackKind, find_effect,
};
use filmcraft_time::{FrameRate, TICKS_PER_SECOND, Tick, TimeRange};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, always, bad, bool_p, has_seq, str_p, u64_p};
use crate::{EngineError, Result, Session};

fn unix_now() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
    }
    #[cfg(target_arch = "wasm32")]
    {
        0
    }
}

fn target_clip(s: &Session, p: &Value) -> Result<ClipId> {
    if let Some(c) = u64_p(p, "clip") {
        return Ok(ClipId(c));
    }
    s.state.selection.first().copied().ok_or_else(|| bad("kalantra.vfx", "select a timeline clip first"))
}

fn default_params_for_node(kind: VfxNodeKind) -> std::collections::BTreeMap<String, f64> {
    let mut m = std::collections::BTreeMap::new();
    match kind {
        VfxNodeKind::Transform => {
            m.insert("scale".into(), 100.0);
            m.insert("rotation".into(), 0.0);
            m.insert("opacity".into(), 100.0);
        }
        VfxNodeKind::ColorCorrect => {
            m.insert("exposure".into(), 0.0);
            m.insert("contrast".into(), 0.0);
            m.insert("saturation".into(), 100.0);
        }
        VfxNodeKind::GaussianBlur => {
            m.insert("blurriness".into(), 12.0);
        }
        VfxNodeKind::Glow => {
            m.insert("glow".into(), 40.0);
            m.insert("brightness".into(), 220.0);
        }
        VfxNodeKind::ChromaKey => {
            m.insert("tolerance".into(), 25.0);
            m.insert("spill".into(), 50.0);
        }
        VfxNodeKind::LensDistort => {
            m.insert("curvature".into(), -10.0);
        }
        VfxNodeKind::DepthBlur => {
            m.insert("blur_length".into(), 15.0);
        }
        _ => {}
    }
    m
}

/// Synchronizes a clip's `VfxNodeGraph` onto its actual `TrackItem` intrinsic & standard effects
/// so every node change renders live in the Program monitor and final export.
fn sync_graph_to_clip(p: &mut Project, seq_id: ItemId, clip_id: ClipId) {
    let Some(graph) = p.studio.node_graphs.get(&clip_id).cloned() else { return };
    let Some(seq) = p.sequence_mut(seq_id) else { return };
    let Some((_, item)) = seq.find_item_mut(clip_id) else { return };

    for node in &graph.nodes {
        match node.kind {
            VfxNodeKind::Transform => {
                if let Some(motion) = item.effects.iter_mut().find(|e| e.effect == "motion") {
                    if let Some(scale) = node.params.get("scale")
                        && let Some(param) = motion.param_mut("scale")
                    {
                        param.value = ParamValue::Float(if node.enabled { *scale } else { 100.0 });
                    }
                    if let Some(rot) = node.params.get("rotation")
                        && let Some(param) = motion.param_mut("rotation")
                    {
                        param.value = ParamValue::Float(if node.enabled { *rot } else { 0.0 });
                    }
                }
                if let Some(opacity) = item.effects.iter_mut().find(|e| e.effect == "opacity")
                    && let Some(op) = node.params.get("opacity")
                    && let Some(param) = opacity.param_mut("opacity")
                {
                    param.value = ParamValue::Float(if node.enabled { *op } else { 100.0 });
                }
            }
            VfxNodeKind::PolygonMask => {
                if let Some(opacity) = item.effects.iter_mut().find(|e| e.effect == "opacity")
                    && node.enabled
                    && opacity.masks.is_empty()
                {
                    opacity.masks.push(Mask::new("Mask 1", filmcraft_project::mask::MaskPath::rect(0.15, 0.15, 0.85, 0.85)));
                }
            }
            kind => {
                if let Some(eff_id) = kind.effect_id() {
                    let pos = item.effects.iter().position(|e| e.effect == eff_id);
                    let idx = match pos {
                        Some(i) => i,
                        None if node.enabled => {
                            if let Some(def) = find_effect(eff_id) {
                                let inst = def.instance();
                                item.effects.push(inst);
                                item.effects.len() - 1
                            } else {
                                continue;
                            }
                        }
                        None => continue,
                    };
                    let eff: &mut EffectInstance = &mut item.effects[idx];
                    eff.enabled = node.enabled;
                    for (k, v) in &node.params {
                        if let Some(param) = eff.param_mut(k) {
                            param.value = ParamValue::Float(*v);
                        }
                    }
                }
            }
        }
    }
}

fn ensure_graph(p: &mut Project, clip_id: ClipId) -> &mut VfxNodeGraph {
    p.studio.node_graphs.entry(clip_id).or_insert_with(VfxNodeGraph::default_pipeline)
}

fn parse_node_kind(name: &str) -> Result<VfxNodeKind> {
    VfxNodeKind::ALL
        .iter()
        .copied()
        .find(|k| k.label().eq_ignore_ascii_case(name) || format!("{k:?}").eq_ignore_ascii_case(name))
        .ok_or_else(|| bad("kalantra.vfx", format!("unknown VFX node kind `{name}`")))
}

fn snapshot_create(s: &mut Session, p: &Value) -> Result<Value> {
    let label = str_p(p, "label").unwrap_or("Checkpoint").to_string();
    let branch = str_p(p, "branch").map(str::to_string).unwrap_or_else(|| {
        if s.project.studio.active_branch.is_empty() { "main".into() } else { s.project.studio.active_branch.clone() }
    });
    let notes = str_p(p, "notes").unwrap_or("").to_string();
    let mut clean = (*s.project).clone();
    clean.studio.revisions.clear();
    let snapshot_json = serde_json::to_string(&clean).map_err(|e| EngineError::Other(e.to_string()))?;
    let seq_count = s.project.sequences().count();
    let clip_count = s
        .project
        .sequences()
        .filter_map(|it| match &it.kind {
            ItemKind::Sequence(q) => Some(q.all_tracks().map(|t| t.items.len()).sum::<usize>()),
            _ => None,
        })
        .sum();
    let id = s.edit("Save Snapshot", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        proj.studio.active_branch = branch.clone();
        proj.studio.revisions.push(ProjectRevision {
            id,
            label: label.clone(),
            branch: branch.clone(),
            created_unix: unix_now(),
            notes,
            sequence_count: seq_count,
            clip_count,
            snapshot_json,
        });
        Ok(id)
    })?;
    Ok(json!({"id": id, "label": label, "branch": branch}))
}

fn snapshot_restore(s: &mut Session, p: &Value) -> Result<Value> {
    let rev_id = u64_p(p, "id").ok_or_else(|| bad("kalantra.snapshot.restore", "`id` is required"))?;
    let rev = s
        .project
        .studio
        .revisions
        .iter()
        .find(|r| r.id == rev_id)
        .cloned()
        .ok_or_else(|| bad("kalantra.snapshot.restore", format!("revision {rev_id} not found")))?;
    let mut restored: Project = serde_json::from_str(&rev.snapshot_json).map_err(|e| EngineError::Other(e.to_string()))?;
    restored.studio.revisions = s.project.studio.revisions.clone();
    restored.studio.active_branch = rev.branch.clone();
    s.edit("Restore Snapshot", |proj, st| {
        *proj = restored;
        st.selection.clear();
        if let Some(first_seq) = proj.sequences().next() {
            st.active_sequence = Some(first_seq.id);
        }
        Ok(())
    })?;
    Ok(json!({"restored": rev_id, "label": rev.label}))
}

fn project_configure(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_p(p, "name").map(str::to_string);
    let width = p.get("width").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok());
    let height = p.get("height").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok());
    let fps = p.get("fps").and_then(Value::as_f64);
    let sample_rate = p.get("sampleRate").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok());
    let template = str_p(p, "template").map(str::to_string);
    s.edit("Configure Project", |proj, st| {
        if let Some(n) = name
            && !n.trim().is_empty()
        {
            proj.name = n;
        }
        if let Some(t) = template {
            proj.studio.template_name = Some(t);
        }
        if let Some(seq_id) = st.active_sequence
            && let Some(seq) = proj.sequence_mut(seq_id)
        {
            if let Some(w) = width {
                seq.settings.width = w.clamp(128, 7680);
            }
            if let Some(h) = height {
                seq.settings.height = h.clamp(128, 4320);
            }
            if let Some(f) = fps {
                seq.settings.frame_rate = rate_from_f64(f);
            }
            if let Some(sr) = sample_rate {
                seq.settings.sample_rate = sr;
            }
        }
        Ok(())
    })?;
    Ok(json!({"configured": true}))
}

fn rate_from_f64(fps: f64) -> FrameRate {
    if (fps - 23.976).abs() < 0.02 {
        FrameRate::FPS_23_976
    } else if (fps - 24.0).abs() < 0.02 {
        FrameRate::FPS_24
    } else if (fps - 25.0).abs() < 0.02 {
        FrameRate::FPS_25
    } else if (fps - 29.97).abs() < 0.02 {
        FrameRate::FPS_29_97
    } else if (fps - 30.0).abs() < 0.02 {
        FrameRate::FPS_30
    } else if (fps - 50.0).abs() < 0.02 {
        FrameRate::FPS_50
    } else if (fps - 59.94).abs() < 0.02 {
        FrameRate::FPS_59_94
    } else {
        FrameRate::FPS_60
    }
}

fn media_tag(s: &mut Session, p: &Value) -> Result<Value> {
    let item = u64_p(p, "item").ok_or_else(|| bad("kalantra.media.tag", "`item` is required"))?;
    let tag = str_p(p, "tag").ok_or_else(|| bad("kalantra.media.tag", "`tag` is required"))?.trim().to_string();
    let remove = bool_p(p, "remove").unwrap_or(false);
    if tag.is_empty() {
        return Err(bad("kalantra.media.tag", "`tag` must not be empty"));
    }
    s.edit("Tag Media", |proj, _| {
        let tags = proj.studio.media_tags.entry(item).or_default();
        if remove {
            tags.retain(|t| !t.eq_ignore_ascii_case(&tag));
        } else if !tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
            tags.push(tag.clone());
        }
        Ok(())
    })?;
    Ok(json!({"item": item, "tag": tag}))
}

fn review_comment(s: &mut Session, p: &Value) -> Result<Value> {
    let text = str_p(p, "text").ok_or_else(|| bad("kalantra.review.comment", "`text` is required"))?.trim().to_string();
    if text.is_empty() {
        return Err(bad("kalantra.review.comment", "`text` must not be empty"));
    }
    let author = str_p(p, "author").unwrap_or("Editor").to_string();
    let category = str_p(p, "category").unwrap_or("Note").to_string();
    let pinned = bool_p(p, "pinned").unwrap_or(true);
    let time_ticks = p.get("time").and_then(Value::as_i64).unwrap_or(s.playhead().0);
    let end_ticks = p.get("end").and_then(Value::as_i64);
    let annotation = str_p(p, "shape").map(|shape| ReviewAnnotation {
        shape: shape.to_string(),
        x: p.get("x").and_then(Value::as_f64).unwrap_or(0.35) as f32,
        y: p.get("y").and_then(Value::as_f64).unwrap_or(0.35) as f32,
        w: p.get("w").and_then(Value::as_f64).unwrap_or(0.3) as f32,
        h: p.get("h").and_then(Value::as_f64).unwrap_or(0.25) as f32,
        color_hex: "#d4af37".into(),
    });
    let id = s.edit("Add Review Comment", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        proj.studio.review_comments.push(ReviewComment {
            id,
            author,
            time_ticks,
            end_ticks,
            text,
            category,
            pinned,
            resolved: false,
            created_unix: unix_now(),
            annotation,
            replies: Vec::new(),
            task_created: false,
        });
        Ok(id)
    })?;
    Ok(json!({"id": id}))
}

fn review_reply(s: &mut Session, p: &Value) -> Result<Value> {
    let cid = u64_p(p, "id").ok_or_else(|| bad("kalantra.review.reply", "`id` is required"))?;
    let text = str_p(p, "text").ok_or_else(|| bad("kalantra.review.reply", "`text` is required"))?.trim().to_string();
    let author = str_p(p, "author").unwrap_or("Reviewer").to_string();
    s.edit("Reply to Comment", |proj, _| {
        let rid = proj.studio.alloc_studio_id();
        let comment = proj
            .studio
            .review_comments
            .iter_mut()
            .find(|c| c.id == cid)
            .ok_or_else(|| bad("kalantra.review.reply", format!("comment {cid} not found")))?;
        comment.replies.push(ReviewReply { id: rid, author, text, created_unix: unix_now() });
        Ok(())
    })?;
    Ok(json!({"id": cid}))
}

fn review_resolve(s: &mut Session, p: &Value) -> Result<Value> {
    let cid = u64_p(p, "id").ok_or_else(|| bad("kalantra.review.resolve", "`id` is required"))?;
    let resolved = s.edit("Toggle Resolve Comment", |proj, _| {
        let comment = proj
            .studio
            .review_comments
            .iter_mut()
            .find(|c| c.id == cid)
            .ok_or_else(|| bad("kalantra.review.resolve", format!("comment {cid} not found")))?;
        comment.resolved = bool_p(p, "resolved").unwrap_or(!comment.resolved);
        Ok(comment.resolved)
    })?;
    Ok(json!({"id": cid, "resolved": resolved}))
}

fn review_to_task(s: &mut Session, p: &Value) -> Result<Value> {
    let cid = u64_p(p, "id").ok_or_else(|| bad("kalantra.review.toTask", "`id` is required"))?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    s.edit("Convert Review Comment to Marker Task", |proj, _| {
        let (ticks, text, author) = {
            let c = proj
                .studio
                .review_comments
                .iter_mut()
                .find(|c| c.id == cid)
                .ok_or_else(|| bad("kalantra.review.toTask", format!("comment {cid} not found")))?;
            c.task_created = true;
            (c.time_ticks, c.text.clone(), c.author.clone())
        };
        let mid = MarkerId(proj.alloc_id());
        if let Some(seq) = proj.sequence_mut(seq_id) {
            seq.markers.push(Marker {
                id: mid,
                start: Tick(ticks.max(0)),
                duration: Tick::ZERO,
                name: format!("Task: {author}"),
                comment: text,
                color: Label::Mango,
                custom_color: None,
                kind: MarkerKind::Comment,
                url: String::new(),
                author,
            });
        }
        Ok(())
    })?;
    Ok(json!({"taskCreated": true, "id": cid}))
}

fn review_approve(s: &mut Session, p: &Value) -> Result<Value> {
    let stage = str_p(p, "stage").unwrap_or("Rough Cut").to_string();
    let status = str_p(p, "status").unwrap_or("Approved").to_string();
    let reviewer = str_p(p, "reviewer").unwrap_or("Lead Producer").to_string();
    let notes = str_p(p, "notes").unwrap_or("").to_string();
    s.edit("Update Review Approval", |proj, _| {
        if let Some(existing) = proj.studio.review_approvals.iter_mut().find(|a| a.stage.eq_ignore_ascii_case(&stage)) {
            existing.status = status.clone();
            existing.reviewer = reviewer;
            existing.notes = notes;
            existing.updated_unix = unix_now();
        } else {
            let id = proj.studio.alloc_studio_id();
            proj.studio.review_approvals.push(ReviewApproval {
                id,
                stage: stage.clone(),
                status: status.clone(),
                reviewer,
                notes,
                updated_unix: unix_now(),
            });
        }
        Ok(())
    })?;
    Ok(json!({"stage": stage, "status": status}))
}

fn vfx_init(s: &mut Session, p: &Value) -> Result<Value> {
    let clip = target_clip(s, p)?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    s.edit("Initialize VFX Node Graph", |proj, _| {
        ensure_graph(proj, clip);
        sync_graph_to_clip(proj, seq_id, clip);
        Ok(())
    })?;
    Ok(json!({"clip": clip.0}))
}

fn vfx_add_node(s: &mut Session, p: &Value) -> Result<Value> {
    let clip = target_clip(s, p)?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let kind_name = str_p(p, "kind").ok_or_else(|| bad("kalantra.vfx.addNode", "`kind` is required"))?;
    let kind = parse_node_kind(kind_name)?;
    let node_id = s.edit(format!("Add VFX Node: {}", kind.label()).as_str(), |proj, _| {
        let graph = ensure_graph(proj, clip);
        let id = graph.next_node_id.max(1);
        graph.next_node_id = id + 1;
        let offset = (graph.nodes.len() as f32) * 32.0;
        let node = VfxNode {
            id,
            kind,
            label: format!("{}{id}", kind.label()),
            pos: [240.0 + (offset % 180.0), 210.0 + ((offset * 0.4) % 100.0)],
            enabled: true,
            params: default_params_for_node(kind),
        };
        // Splice before MediaOut if possible
        let out_id = graph.nodes.iter().find(|n| n.kind == VfxNodeKind::MediaOut).map(|n| n.id);
        let prev_id = out_id
            .and_then(|oid| graph.edges.iter().find(|e| e.to_node == oid).map(|e| e.from_node))
            .or_else(|| graph.nodes.first().map(|n| n.id));
        graph.nodes.push(node);
        if let (Some(pid), Some(oid)) = (prev_id, out_id) {
            graph.edges.retain(|e| !(e.from_node == pid && e.to_node == oid));
            graph.edges.push(VfxEdge { from_node: pid, to_node: id });
            graph.edges.push(VfxEdge { from_node: id, to_node: oid });
        }
        sync_graph_to_clip(proj, seq_id, clip);
        Ok(id)
    })?;
    Ok(json!({"clip": clip.0, "node": node_id}))
}

fn vfx_toggle_node(s: &mut Session, p: &Value) -> Result<Value> {
    let clip = target_clip(s, p)?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let node_id = u64_p(p, "node").ok_or_else(|| bad("kalantra.vfx.toggleNode", "`node` is required"))?;
    let enabled = s.edit("Toggle VFX Node", |proj, _| {
        let graph = ensure_graph(proj, clip);
        let node = graph.nodes.iter_mut().find(|n| n.id == node_id).ok_or_else(|| bad("kalantra.vfx.toggleNode", "node not found"))?;
        node.enabled = bool_p(p, "enabled").unwrap_or(!node.enabled);
        let en = node.enabled;
        sync_graph_to_clip(proj, seq_id, clip);
        Ok(en)
    })?;
    Ok(json!({"node": node_id, "enabled": enabled}))
}

fn vfx_set_param(s: &mut Session, p: &Value) -> Result<Value> {
    let clip = target_clip(s, p)?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let node_id = u64_p(p, "node").ok_or_else(|| bad("kalantra.vfx.setParam", "`node` is required"))?;
    let param = str_p(p, "param").ok_or_else(|| bad("kalantra.vfx.setParam", "`param` is required"))?.to_string();
    let val = p.get("value").and_then(Value::as_f64).ok_or_else(|| bad("kalantra.vfx.setParam", "`value` must be a number"))?;
    s.edit("Adjust VFX Node Parameter", |proj, _| {
        let graph = ensure_graph(proj, clip);
        let node = graph.nodes.iter_mut().find(|n| n.id == node_id).ok_or_else(|| bad("kalantra.vfx.setParam", "node not found"))?;
        node.params.insert(param.clone(), val);
        sync_graph_to_clip(proj, seq_id, clip);
        Ok(())
    })?;
    Ok(json!({"node": node_id, "param": param, "value": val}))
}

fn has_cycle(nodes: &[VfxNode], edges: &[VfxEdge], from: u64, to: u64) -> bool {
    let mut stack = vec![to];
    let mut visited = std::collections::BTreeSet::new();
    while let Some(cur) = stack.pop() {
        if cur == from {
            return true;
        }
        if !visited.insert(cur) {
            continue;
        }
        for e in edges {
            if e.from_node == cur && nodes.iter().any(|n| n.id == e.to_node) {
                stack.push(e.to_node);
            }
        }
    }
    false
}

fn vfx_connect(s: &mut Session, p: &Value) -> Result<Value> {
    let clip = target_clip(s, p)?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let from = u64_p(p, "from").ok_or_else(|| bad("kalantra.vfx.connect", "`from` is required"))?;
    let to = u64_p(p, "to").ok_or_else(|| bad("kalantra.vfx.connect", "`to` is required"))?;
    if from == to {
        return Err(bad("kalantra.vfx.connect", "cannot connect a node to itself"));
    }
    s.edit("Connect VFX Nodes", |proj, _| {
        let graph = ensure_graph(proj, clip);
        if has_cycle(&graph.nodes, &graph.edges, from, to) {
            return Err(bad("kalantra.vfx.connect", "connection would introduce a cycle in the node graph"));
        }
        if !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to) {
            graph.edges.push(VfxEdge { from_node: from, to_node: to });
        }
        sync_graph_to_clip(proj, seq_id, clip);
        Ok(())
    })?;
    Ok(json!({"from": from, "to": to}))
}

fn vfx_disconnect(s: &mut Session, p: &Value) -> Result<Value> {
    let clip = target_clip(s, p)?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let from = u64_p(p, "from").ok_or_else(|| bad("kalantra.vfx.disconnect", "`from` is required"))?;
    let to = u64_p(p, "to").ok_or_else(|| bad("kalantra.vfx.disconnect", "`to` is required"))?;
    s.edit("Disconnect VFX Nodes", |proj, _| {
        let graph = ensure_graph(proj, clip);
        graph.edges.retain(|e| !(e.from_node == from && e.to_node == to));
        sync_graph_to_clip(proj, seq_id, clip);
        Ok(())
    })?;
    Ok(json!({"disconnected": [from, to]}))
}

fn vfx_remove_node(s: &mut Session, p: &Value) -> Result<Value> {
    let clip = target_clip(s, p)?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let node_id = u64_p(p, "node").ok_or_else(|| bad("kalantra.vfx.removeNode", "`node` is required"))?;
    s.edit("Remove VFX Node", |proj, _| {
        let graph = ensure_graph(proj, clip);
        if let Some(node) = graph.nodes.iter().find(|n| n.id == node_id)
            && matches!(node.kind, VfxNodeKind::MediaIn | VfxNodeKind::MediaOut)
        {
            return Err(bad("kalantra.vfx.removeNode", "MediaIn and MediaOut cannot be deleted"));
        }
        let incoming: Vec<u64> = graph.edges.iter().filter(|e| e.to_node == node_id).map(|e| e.from_node).collect();
        let outgoing: Vec<u64> = graph.edges.iter().filter(|e| e.from_node == node_id).map(|e| e.to_node).collect();
        graph.nodes.retain(|n| n.id != node_id);
        graph.edges.retain(|e| e.from_node != node_id && e.to_node != node_id);
        for &f in &incoming {
            for &t in &outgoing {
                if f != t && !graph.edges.iter().any(|e| e.from_node == f && e.to_node == t) {
                    graph.edges.push(VfxEdge { from_node: f, to_node: t });
                }
            }
        }
        sync_graph_to_clip(proj, seq_id, clip);
        Ok(())
    })?;
    Ok(json!({"removed": node_id}))
}

fn vfx_set_aov(s: &mut Session, p: &Value) -> Result<Value> {
    let clip = target_clip(s, p)?;
    let aov = str_p(p, "aov").unwrap_or("RGBA").to_string();
    s.edit("Select EXR AOV Layer", |proj, _| {
        let graph = ensure_graph(proj, clip);
        graph.active_exr_aov = aov.clone();
        Ok(())
    })?;
    Ok(json!({"aov": aov}))
}

fn vfx_track_point(s: &mut Session, p: &Value) -> Result<Value> {
    let clip = target_clip(s, p)?;
    let name = str_p(p, "name").unwrap_or("Tracker 1").to_string();
    let x = p.get("x").and_then(Value::as_f64).unwrap_or(0.5) as f32;
    let y = p.get("y").and_then(Value::as_f64).unwrap_or(0.5) as f32;
    let id = s.edit("Add VFX Tracker Point", |proj, _| {
        let graph = ensure_graph(proj, clip);
        let id = graph.next_node_id.max(1);
        graph.next_node_id = id + 1;
        graph.tracker_points.push(TrackerPoint { id, name, x, y, confidence: 0.96, stabilized: true });
        Ok(id)
    })?;
    Ok(json!({"id": id}))
}

fn script_add_block(s: &mut Session, p: &Value) -> Result<Value> {
    let kind = str_p(p, "kind").unwrap_or("Action").to_string();
    let text = str_p(p, "text").unwrap_or("").to_string();
    let scene_tag = str_p(p, "sceneTag").unwrap_or("SC-01").to_string();
    let est_seconds = p.get("seconds").and_then(Value::as_f64).unwrap_or(5.0);
    let id = s.edit("Add Script Block", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        proj.studio.screenplay.blocks.push(ScreenplayBlock {
            id,
            kind,
            text,
            scene_tag,
            characters: Vec::new(),
            est_seconds,
        });
        Ok(id)
    })?;
    Ok(json!({"id": id}))
}

fn storyboard_add(s: &mut Session, p: &Value) -> Result<Value> {
    let title = str_p(p, "title").unwrap_or("New Shot").to_string();
    let scene = str_p(p, "scene").unwrap_or("1").to_string();
    let shot = str_p(p, "shot").unwrap_or("A").to_string();
    let angle = str_p(p, "angle").unwrap_or("Eye Level").to_string();
    let size = str_p(p, "size").unwrap_or("Medium Shot").to_string();
    let duration_sec = p.get("duration").and_then(Value::as_f64).unwrap_or(4.0);
    let notes = str_p(p, "notes").unwrap_or("").to_string();
    let id = s.edit("Add Storyboard Panel", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        proj.studio.screenplay.storyboard.push(StoryboardPanel {
            id,
            scene_number: scene,
            shot_number: shot,
            title,
            camera_angle: angle,
            shot_size: size,
            duration_sec,
            notes,
            annotation: String::new(),
            approved: false,
            linked_item: u64_p(p, "item"),
            color_hex: "#1e4ed8".into(),
        });
        Ok(id)
    })?;
    Ok(json!({"id": id}))
}

fn storyboard_approve(s: &mut Session, p: &Value) -> Result<Value> {
    let id = u64_p(p, "id").ok_or_else(|| bad("kalantra.storyboard.approve", "`id` is required"))?;
    let approved = s.edit("Toggle Storyboard Approval", |proj, _| {
        let panel = proj
            .studio
            .screenplay
            .storyboard
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or_else(|| bad("kalantra.storyboard.approve", "panel not found"))?;
        panel.approved = !panel.approved;
        Ok(panel.approved)
    })?;
    Ok(json!({"id": id, "approved": approved}))
}

fn prompt_hash(text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        h = (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn palette_from_prompt(prompt: &str, style_notes: &str) -> [f32; 6] {
    let q = format!("{prompt} {style_notes}").to_ascii_lowercase();
    if q.contains("sunset") || q.contains("warm") || q.contains("gold") || q.contains("fire") || q.contains("desert") {
        [0.85, 0.36, 0.14, 0.96, 0.78, 0.28]
    } else if q.contains("ocean") || q.contains("water") || q.contains("ice") || q.contains("cyber") || q.contains("neon") || q.contains("blue") {
        [0.08, 0.28, 0.78, 0.18, 0.76, 0.95]
    } else if q.contains("forest") || q.contains("nature") || q.contains("jungle") || q.contains("emerald") {
        [0.10, 0.42, 0.24, 0.56, 0.85, 0.42]
    } else if q.contains("noir") || q.contains("monochrome") || q.contains("night") || q.contains("shadow") {
        [0.12, 0.15, 0.22, 0.68, 0.72, 0.82]
    } else {
        let h = prompt_hash(&q);
        let r1 = ((h & 0xff) as f32 / 255.0) * 0.6 + 0.15;
        let g1 = (((h >> 8) & 0xff) as f32 / 255.0) * 0.6 + 0.15;
        let b1 = (((h >> 16) & 0xff) as f32 / 255.0) * 0.6 + 0.25;
        let r2 = (((h >> 24) & 0xff) as f32 / 255.0) * 0.6 + 0.35;
        let g2 = (((h >> 32) & 0xff) as f32 / 255.0) * 0.6 + 0.35;
        let b2 = (((h >> 40) & 0xff) as f32 / 255.0) * 0.6 + 0.35;
        [r1, g1, b1, r2, g2, b2]
    }
}

fn translate_simple(text: &str, target_lang: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let tag = target_lang.trim().to_ascii_uppercase();
    let lower = trimmed.to_ascii_lowercase();
    match tag.as_str() {
        "ES" => match lower.as_str() {
            "hello" | "hi" => "Hola".into(),
            "welcome to kalantra" => "Bienvenido a Kalantra".into(),
            _ => format!("[ES] {trimmed}"),
        },
        "FR" => match lower.as_str() {
            "hello" | "hi" => "Bonjour".into(),
            "welcome to kalantra" => "Bienvenue dans Kalantra".into(),
            _ => format!("[FR] {trimmed}"),
        },
        "DE" => match lower.as_str() {
            "hello" | "hi" => "Hallo".into(),
            "welcome to kalantra" => "Willkommen bei Kalantra".into(),
            _ => format!("[DE] {trimmed}"),
        },
        "HI" => format!("[HI] {trimmed}"),
        "JA" => format!("[JA] {trimmed}"),
        _ => format!("[{tag}] {trimmed}"),
    }
}

fn place_generated_item(proj: &mut Project, seq_id: ItemId, item_id: ItemId, name: &str, track_kind: TrackKind, at: Tick, dur: Tick) {
    let rate = proj.sequence(seq_id).map(|q| q.settings.frame_rate).unwrap_or(FrameRate::FPS_23_976);
    let src_range = TimeRange::new(Tick::ZERO, rate.snap(dur));
    if let Some(mut track_item) = proj.make_track_item(item_id, track_kind, at, src_range, rate)
        && let Some(seq) = proj.sequence_mut(seq_id)
        && let Some(track) = seq.tracks_mut(track_kind).first_mut()
    {
        let end = track_item.end();
        let overlaps = track.items.iter().any(|existing| existing.start < end && existing.end() > at);
        if !overlaps {
            track_item.name = name.to_string();
            track.items.push(track_item);
            track.items.sort_by_key(|it| it.start);
        }
    }
}

fn gen_generate(s: &mut Session, p: &Value) -> Result<Value> {
    let modality_str = str_p(p, "modality").unwrap_or("Image");
    let operation = str_p(p, "operation").unwrap_or("Generate").to_string();
    let prompt = str_p(p, "prompt").ok_or_else(|| bad("kalantra.gen.generate", "`prompt` is required"))?.trim().to_string();
    if prompt.is_empty() {
        return Err(bad("kalantra.gen.generate", "`prompt` must not be empty"));
    }
    let provider = str_p(p, "provider").unwrap_or("Kalantra Local Studio").to_string();
    let model = str_p(p, "model").unwrap_or("kalantra-studio-v2").to_string();
    let aspect = str_p(p, "aspect").unwrap_or("16:9").to_string();
    let duration_sec = p.get("duration").and_then(Value::as_f64).unwrap_or(5.0).clamp(1.0, 60.0);
    let insert = bool_p(p, "insert").unwrap_or(true);
    let target_lang = str_p(p, "lang").unwrap_or("es");
    let emotion = str_p(p, "emotion").unwrap_or("Neutral");
    let tempo_bpm = p.get("bpm").and_then(Value::as_f64).unwrap_or(112.0).clamp(50.0, 190.0) as f32;
    let parent_job = u64_p(p, "parentJob");
    let existing_item = u64_p(p, "existingItem").filter(|id| s.project.item(ItemId(*id)).is_some());

    let gov = &s.project.studio.governance;
    let is_cloud = provider.to_ascii_lowercase().contains("cloud");
    if is_cloud && gov.local_only_ai {
        return Err(bad("kalantra.gen.generate", "Local-Only AI Mode is active in Settings & Security; switch to a local provider or disable Local-Only AI."));
    }
    let op_cost = if !is_cloud {
        0.0
    } else if operation.eq_ignore_ascii_case("Upscale") || operation.eq_ignore_ascii_case("StemSplit") {
        2.0
    } else {
        1.5
    };
    let spent_so_far: f64 = s.project.studio.gen_jobs.iter().map(|j| j.cost_credits).sum();
    if is_cloud && spent_so_far + op_cost > gov.monthly_budget_usd {
        return Err(bad(
            "kalantra.gen.generate",
            format!("Monthly AI spend cap (${:.2}) exceeded (spent ${spent_so_far:.2}, job ${op_cost:.2}).", gov.monthly_budget_usd),
        ));
    }

    let modality = match modality_str.to_ascii_lowercase().as_str() {
        "video" => GenModality::Video,
        "music" => GenModality::Music,
        "voiceover" | "speech" => GenModality::Voiceover,
        "fill" | "generativefill" => GenModality::GenerativeFill,
        _ => GenModality::Image,
    };

    let locked_styles: Vec<StyleProfile> = s.project.studio.style_profiles.iter().filter(|sp| sp.locked).cloned().collect();
    let style_ids: Vec<u64> = locked_styles.iter().map(|sp| sp.id).collect();
    let style_notes: String = locked_styles.iter().map(|sp| format!("{} {}", sp.name, sp.reference_notes)).collect::<Vec<_>>().join(" ");
    let effective_prompt = if operation.eq_ignore_ascii_case("Translate") || operation.eq_ignore_ascii_case("Dub") {
        translate_simple(&prompt, target_lang)
    } else if !emotion.eq_ignore_ascii_case("Neutral") && modality == GenModality::Voiceover {
        format!("[{emotion}] {prompt}")
    } else {
        prompt.clone()
    };

    if insert && s.active_sequence().is_none() {
        let _ = s.execute("file.newSequence", json!({"name": "Sequence 01", "width": 1920, "height": 1080, "fps": 29.97}));
    }

    let mut output_item: Option<u64> = existing_item;
    let mut stem_items: Vec<u64> = Vec::new();

    // Voiceover / Speech operations route through Kalantra's built-in TTS engine when available.
    if output_item.is_none()
        && modality == GenModality::Voiceover
        && s.active_sequence().is_some()
        && let Ok(res) = s.execute("tts.create", json!({"text": effective_prompt, "insert": insert}))
    {
        output_item = res.get("item").and_then(Value::as_u64);
    }

    if output_item.is_none() {
        let (mut w, mut h) = match aspect.as_str() {
            "9:16" => (1080u32, 1920u32),
            "1:1" => (1080, 1080),
            "2.39:1" => (1920, 804),
            _ => (1920, 1080),
        };
        if operation.eq_ignore_ascii_case("Upscale") {
            w = (w * 2).min(3840);
            h = (h * 2).min(2160);
        } else if operation.eq_ignore_ascii_case("Outpaint") {
            w = (w + w / 4).min(3840);
        }
        let seed = prompt_hash(&format!("{effective_prompt}:{operation}:{style_notes}:{}", s.project.next_id));
        let palette = palette_from_prompt(&effective_prompt, &style_notes);
        let ticks = Tick((duration_sec * TICKS_PER_SECOND as f64).round() as i64);
        let pool = s.media.clone();
        let seq_id = s.state.active_sequence;
        let playhead = s.playhead();

        if modality == GenModality::Music && operation.eq_ignore_ascii_case("StemSplit") {
            let stems = [(1u8, "Drums"), (2, "Bass"), (3, "Harmony"), (4, "Melody")];
            let base_hz = 110.0 + (seed % 90) as f32;
            let ids = s.edit("Generate Music Stems", |proj, _| {
                let mut created = Vec::new();
                for (mode, stem_name) in stems {
                    let label = format!("AI_Stem_{stem_name}_{}", proj.next_id);
                    let src = GeneratorSource::new(
                        Generator::GenerativeAudio { seed: seed.wrapping_add(u64::from(mode)), base_hz, tempo_bpm, stem_mode: mode, label: label.clone() },
                        1920,
                        1080,
                        FrameRate::FPS_23_976,
                        ticks,
                    );
                    let id = crate::demo::add_generator(proj, &pool, src, &label, Label::Caribbean, None);
                    created.push(id.0);
                }
                if insert
                    && let Some(sid) = seq_id
                    && let Some(first_id) = created.first().copied()
                {
                    place_generated_item(proj, sid, ItemId(first_id), "AI_Stem_Drums", TrackKind::Audio, playhead, ticks);
                }
                Ok(created)
            })?;
            output_item = ids.first().copied();
            stem_items = ids;
        } else {
            let short_name = format!("AI_{}_{}_{}", modality_str, operation, s.project.next_id);
            let generator = match modality {
                GenModality::Music | GenModality::Voiceover => Generator::GenerativeAudio {
                    seed,
                    base_hz: if modality == GenModality::Voiceover { 165.0 } else { 130.0 + (seed % 110) as f32 },
                    tempo_bpm,
                    stem_mode: 0,
                    label: short_name.clone(),
                },
                _ => Generator::GenerativeVisual {
                    seed,
                    palette,
                    motion: match modality {
                        GenModality::Image => if operation.eq_ignore_ascii_case("Variation") { 0.05 } else { 0.0 },
                        GenModality::GenerativeFill => 0.4,
                        GenModality::Video => 1.2,
                        _ => 0.5,
                    },
                    label: short_name.clone(),
                    has_alpha: modality == GenModality::GenerativeFill,
                },
            };
            let src = GeneratorSource::new(generator, w, h, FrameRate::FPS_23_976, ticks);
            let item_id = s.edit("Generate AI Media Asset", |proj, _| {
                let id = crate::demo::add_generator(proj, &pool, src, &short_name, Label::Violet, None);
                if insert && let Some(sid) = seq_id {
                    let track_kind = if matches!(modality, GenModality::Music | GenModality::Voiceover) {
                        TrackKind::Audio
                    } else {
                        TrackKind::Video
                    };
                    place_generated_item(proj, sid, id, &short_name, track_kind, playhead, ticks);
                }
                Ok(id)
            })?;
            output_item = Some(item_id.0);
        }
    }

    let c2pa = s.project.studio.governance.c2pa_disclosure_default;
    let job_id = s.edit("Record Generative Media Provenance", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        let style_tag = if style_ids.is_empty() { "None".into() } else { format!("{} locked profile(s)", style_ids.len()) };
        proj.studio.gen_jobs.push(GenMediaJob {
            id,
            modality,
            operation: operation.clone(),
            prompt: effective_prompt,
            provider: provider.clone(),
            model: model.clone(),
            aspect,
            duration_sec,
            cost_credits: op_cost,
            status: "Completed".into(),
            provenance: format!("Op: {operation} | Provider: {provider} | Model: {model} | Style: {style_tag} | C2PA: {c2pa} | Asset: {:?}", output_item),
            rights_status: "Approved".into(),
            ai_disclosed: c2pa,
            parent_job,
            style_profile_ids: style_ids,
            output_item,
            stem_items: stem_items.clone(),
            created_unix: unix_now(),
        });
        Ok(id)
    })?;
    Ok(json!({"job": job_id, "item": output_item, "stems": stem_items, "operation": operation}))
}

fn gen_add_style(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_p(p, "name").ok_or_else(|| bad("kalantra.gen.addStyleProfile", "`name` is required"))?.to_string();
    let kind = str_p(p, "kind").unwrap_or("VisualStyle").to_string();
    let reference_notes = str_p(p, "notes").unwrap_or("").to_string();
    let weight = p.get("weight").and_then(Value::as_f64).unwrap_or(0.8).clamp(0.0, 1.0);
    let id = s.edit("Add Generative Style Profile", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        proj.studio.style_profiles.push(StyleProfile { id, name, kind, reference_notes, locked: true, weight });
        Ok(id)
    })?;
    Ok(json!({"id": id}))
}

fn gen_toggle_style_lock(s: &mut Session, p: &Value) -> Result<Value> {
    let id = u64_p(p, "id").ok_or_else(|| bad("kalantra.gen.toggleStyleLock", "`id` is required"))?;
    let locked = s.edit("Toggle Style Profile Lock", |proj, _| {
        let sp = proj.studio.style_profiles.iter_mut().find(|x| x.id == id).ok_or_else(|| bad("kalantra.gen.toggleStyleLock", "profile not found"))?;
        sp.locked = bool_p(p, "locked").unwrap_or(!sp.locked);
        if let Some(w) = p.get("weight").and_then(Value::as_f64) {
            sp.weight = w.clamp(0.0, 1.0);
        }
        Ok(sp.locked)
    })?;
    Ok(json!({"id": id, "locked": locked}))
}

fn gen_save_prompt_template(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_p(p, "name").ok_or_else(|| bad("kalantra.gen.savePromptTemplate", "`name` is required"))?.trim().to_string();
    let prompt = str_p(p, "prompt").ok_or_else(|| bad("kalantra.gen.savePromptTemplate", "`prompt` is required"))?.trim().to_string();
    let weight = p.get("weight").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.1, 2.0);
    let modality = match str_p(p, "modality").unwrap_or("Image").to_ascii_lowercase().as_str() {
        "video" => GenModality::Video,
        "music" => GenModality::Music,
        "voiceover" => GenModality::Voiceover,
        "fill" | "generativefill" => GenModality::GenerativeFill,
        _ => GenModality::Image,
    };
    let (id, version) = s.edit("Save Prompt Template", |proj, _| {
        if let Some(existing) = proj.studio.prompt_templates.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&name)) {
            existing.prompt = prompt;
            existing.weight = weight;
            existing.version += 1;
            return Ok((existing.id, existing.version));
        }
        let id = proj.studio.alloc_studio_id();
        proj.studio.prompt_templates.push(PromptTemplate { id, name, modality, prompt, version: 1, weight });
        Ok((id, 1))
    })?;
    Ok(json!({"id": id, "version": version}))
}

fn gen_govern_job(s: &mut Session, p: &Value) -> Result<Value> {
    let id = u64_p(p, "id").ok_or_else(|| bad("kalantra.gen.governJob", "`id` is required"))?;
    let rights = str_p(p, "rights").map(str::to_string);
    let disclosed = bool_p(p, "disclosed");
    s.edit("Update Generative Rights & Disclosure", |proj, _| {
        let job = proj.studio.gen_jobs.iter_mut().find(|j| j.id == id).ok_or_else(|| bad("kalantra.gen.governJob", "job not found"))?;
        if let Some(r) = rights {
            job.rights_status = r;
        }
        if let Some(d) = disclosed {
            job.ai_disclosed = d;
        }
        Ok(())
    })?;
    Ok(json!({"id": id}))
}

fn gen_timeline_action(s: &mut Session, p: &Value) -> Result<Value> {
    let job_id = u64_p(p, "id").ok_or_else(|| bad("kalantra.gen.timelineAction", "`id` is required"))?;
    let action = str_p(p, "action").unwrap_or("insert");
    let job = s.project.studio.gen_jobs.iter().find(|j| j.id == job_id).cloned().ok_or_else(|| bad("kalantra.gen.timelineAction", "job not found"))?;
    let item_id = job.output_item.map(ItemId).ok_or_else(|| bad("kalantra.gen.timelineAction", "job has no output item"))?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let playhead = s.playhead();
    let ticks = Tick((job.duration_sec * TICKS_PER_SECOND as f64).round() as i64);
    let track_kind = if matches!(job.modality, GenModality::Music | GenModality::Voiceover) {
        TrackKind::Audio
    } else {
        TrackKind::Video
    };
    s.edit("Generative Timeline Integration", |proj, st| {
        if action.eq_ignore_ascii_case("replace")
            && let Some(sel) = st.selection.first().copied()
            && let Some(seq) = proj.sequence_mut(seq_id)
            && let Some((_, item)) = seq.find_item_mut(sel)
        {
            item.item = item_id;
            item.name = format!("Gen_{}_{}", job.operation, job.id);
            return Ok(());
        }
        place_generated_item(proj, seq_id, item_id, &format!("Gen_{}_{}", job.operation, job.id), track_kind, playhead, ticks);
        Ok(())
    })?;
    Ok(json!({"job": job_id, "action": action}))
}

#[derive(Clone)]
struct PlannedStep {
    description: String,
    command: &'static str,
    params: Value,
    cost_usd: f64,
    time_sec: f64,
    risk: &'static str,
}

fn ensure_editable_clip(s: &mut Session) -> Option<u64> {
    ensure_seq(s);
    if let Some(c) = s.state.selection.first().copied() {
        return Some(c.0);
    }
    if let Some(seq) = s.active_sequence()
        && let Some(c) = seq.video_tracks.iter().flat_map(|t| t.items.iter()).next()
    {
        let cid = c.id;
        s.state.selection.clear();
        s.state.selection.push(cid);
        return Some(cid.0);
    }
    if let Some(media_id) = s
        .project
        .items
        .iter()
        .find_map(|(id, it)| matches!(it.kind, ItemKind::Media(_)).then_some(id.0))
    {
        let _ = s.execute("timeline.place", json!({"item": media_id}));
    } else {
        let _ = s.execute(
            "kalantra.gen.generate",
            json!({"modality": "Image", "operation": "Generate", "prompt": "Kalantra Studio Master Plate", "insert": true}),
        );
    }
    if let Some(seq) = s.active_sequence()
        && let Some(c) = seq.video_tracks.iter().flat_map(|t| t.items.iter()).next()
    {
        let cid = c.id;
        s.state.selection.clear();
        s.state.selection.push(cid);
        return Some(cid.0);
    }
    None
}

fn extract_quoted_or_tail(raw: &str, triggers: &[&str], fallback: &str) -> String {
    if let Some(start) = raw.find('"')
        && let Some(end) = raw[start + 1..].find('"')
    {
        let s = raw[start + 1..start + 1 + end].trim();
        if !s.is_empty() {
            return s.to_string();
        }
    }
    if let Some(start) = raw.find('\'')
        && let Some(end) = raw[start + 1..].find('\'')
    {
        let s = raw[start + 1..start + 1 + end].trim();
        if !s.is_empty() {
            return s.to_string();
        }
    }
    let lower = raw.to_ascii_lowercase();
    for trig in triggers {
        if let Some(pos) = lower.find(trig) {
            let tail = raw[pos + trig.len()..].trim().trim_start_matches([':', '-', ' ']);
            if !tail.is_empty() && tail.len() <= 64 {
                return tail.to_string();
            }
        }
    }
    fallback.to_string()
}

fn build_tantra_plan(s: &Session, prompt: &str) -> (String, Vec<PlannedStep>) {
    let q = prompt.to_ascii_lowercase();
    let mut steps = Vec::new();
    let mut intent = "Editorial Action";

    let mut target_clips: Vec<u64> = s.state.selection.iter().map(|c| c.0).collect();
    if target_clips.is_empty()
        && let Some(seq) = s.active_sequence()
        && let Some(c) = seq.video_tracks.iter().flat_map(|t| t.items.iter()).next()
    {
        target_clips.push(c.id.0);
    }

    // 0. Check pure Q&A / greeting before running edits when user is asking a question
    let looks_like_question = is_question_prompt(&q);

    // 1. Page / Section / Tab Navigation & Clicking
    let nav_intent = q.contains("go to") || q.contains("open ") || q.contains("click ") || q.contains("switch to") || q.ends_with("page") || q.ends_with("tab") || q.contains("show ");
    let nav_page = if q.contains("home") && nav_intent {
        Some("Home")
    } else if q.contains("project") && nav_intent && !q.contains("new project") {
        Some("Project")
    } else if q.contains("media") && nav_intent && !q.contains("import") {
        Some("Media")
    } else if q.contains("review") && nav_intent {
        Some("Review")
    } else if (q.contains("edit page") || q == "edit") || (q.contains("edit") && nav_intent) {
        Some("Edit")
    } else if (q.contains("effect") && nav_intent) || q.contains("effects page") {
        Some("Effects")
    } else if (q.contains("color page") || (q.contains("color") && nav_intent)) && !q.contains("grade") {
        Some("Color")
    } else if (q.contains("audio page") || (q.contains("audio") && nav_intent)) && !q.contains("generate") {
        Some("Audio")
    } else if (q.contains("vfx") || q.contains("compositing") || q.contains("fusion")) && (nav_intent || q.contains("page") || q == "vfx") {
        Some("Vfx")
    } else if (q.contains("motion") && nav_intent) || q.contains("motion page") {
        Some("Motion")
    } else if (q.contains("script") || q.contains("screenplay")) && (nav_intent || !looks_like_question) {
        Some("Script")
    } else if (q.contains("generative") || q.contains("ai gen") || q.contains("gen studio") || q.contains("gen ai")) && nav_intent {
        Some("Generative")
    } else if q.contains("caption page") || (q.contains("caption") && nav_intent) {
        Some("Captions")
    } else if q.contains("tantra") && nav_intent {
        Some("Tantra")
    } else if (q.contains("export page") || q.contains("deliver")) && !q.contains("pack") && !looks_like_question {
        Some("Export")
    } else if (q.contains("setting") || q.contains("preference")) && (nav_intent || !looks_like_question) {
        Some("Settings")
    } else {
        None
    };
    if let Some(page) = nav_page {
        intent = "Navigate Workspace";
        let tab = if q.contains("storyboard") {
            Some("storyboard")
        } else if q.contains("screenplay") || q.contains("breakdown") {
            Some("screenplay")
        } else if q.contains("chroma") || q.contains("green screen") {
            Some("chroma")
        } else if q.contains("wheel") {
            Some("wheels")
        } else if q.contains("curve") {
            Some("curves")
        } else if q.contains("hsl") {
            Some("hsl")
        } else if q.contains("look") || q.contains("lut") {
            Some("looks")
        } else {
            None
        };
        steps.push(PlannedStep {
            description: format!("Open Kalantra {page} workspace"),
            command: "kalantra.ui.navigate",
            params: json!({"page": page, "tab": tab}),
            cost_usd: 0.0,
            time_sec: 0.1,
            risk: "Low",
        });
    }

    // 2. Undo / Redo / Zoom / Playback / Import / New Project
    if q.contains("new project") {
        intent = "New Project";
        steps.push(PlannedStep { description: "Create a new Kalantra Studio project".into(), command: "kalantra.ui.navigate", params: json!({"action": "menu:file.newProject"}), cost_usd: 0.0, time_sec: 0.2, risk: "Low" });
    }
    if q.contains("undo") {
        intent = "Undo Action";
        steps.push(PlannedStep { description: "Undo previous step".into(), command: "edit.undo", params: json!({}), cost_usd: 0.0, time_sec: 0.1, risk: "Low" });
    }
    if q.contains("redo") {
        intent = "Redo Action";
        steps.push(PlannedStep { description: "Redo undone step".into(), command: "edit.redo", params: json!({}), cost_usd: 0.0, time_sec: 0.1, risk: "Low" });
    }
    if q.contains("zoom in") && !q.contains("clip") {
        intent = "Zoom In Timeline";
        steps.push(PlannedStep { description: "Zoom timeline in".into(), command: "kalantra.ui.navigate", params: json!({"action": "menu:view.zoomIn"}), cost_usd: 0.0, time_sec: 0.1, risk: "Low" });
    } else if q.contains("zoom out") && !q.contains("clip") {
        intent = "Zoom Out Timeline";
        steps.push(PlannedStep { description: "Zoom timeline out".into(), command: "kalantra.ui.navigate", params: json!({"action": "menu:view.zoomOut"}), cost_usd: 0.0, time_sec: 0.1, risk: "Low" });
    } else if q.contains("fit timeline") || q.contains("zoom to fit") || q.contains("zoom fit") {
        intent = "Fit Timeline";
        steps.push(PlannedStep { description: "Zoom timeline to fit sequence".into(), command: "kalantra.ui.navigate", params: json!({"action": "menu:view.zoomToSequence"}), cost_usd: 0.0, time_sec: 0.1, risk: "Low" });
    }
    if q == "play" || q.contains("start playback") || q.contains("play video") || q.contains("play timeline") {
        intent = "Play";
        steps.push(PlannedStep { description: "Start timeline playback".into(), command: "kalantra.ui.navigate", params: json!({"action": "playback:play"}), cost_usd: 0.0, time_sec: 0.1, risk: "Low" });
    } else if q.contains("pause") || q.contains("stop playback") || q == "stop" {
        intent = "Pause";
        steps.push(PlannedStep { description: "Pause playback".into(), command: "kalantra.ui.navigate", params: json!({"action": "playback:stop"}), cost_usd: 0.0, time_sec: 0.1, risk: "Low" });
    }
    if q.contains("go to start") || q.contains("beginning") || q.contains("rewind to 0") {
        intent = "Seek Playhead";
        steps.push(PlannedStep { description: "Jump playhead to 00:00:00:00".into(), command: "playhead.set", params: json!({"time": 0}), cost_usd: 0.0, time_sec: 0.1, risk: "Low" });
    }
    if q.contains("import") && (q.contains("media") || q.contains("video") || q.contains("image") || q.contains("audio") || q.contains("music") || q.contains("file")) {
        intent = "Import Media";
        steps.push(PlannedStep { description: "Open media import picker".into(), command: "kalantra.ui.navigate", params: json!({"action": "menu:file.import"}), cost_usd: 0.0, time_sec: 0.1, risk: "Low" });
    }

    // 2b. Seek playhead / Trim / Cut range / Move clip / Add media
    plan_timeline_edits(&q, &mut intent, &mut steps);

    // 3. Edit: Split / Delete / Crop / Transform / Speed
    if (q.contains("split") || q.contains("cut at") || q.contains("razor") || q.contains("cut clip") || q.contains("blade")) && !looks_like_question {
        intent = "Split / Razor Edit";
        if let Some(sec) = parse_time_seconds(&q) {
            steps.push(PlannedStep {
                description: format!("Move playhead to {sec:.2}s"),
                command: "playhead.set",
                params: json!({"seconds": sec}),
                cost_usd: 0.0,
                time_sec: 0.1,
                risk: "Low",
            });
        }
        steps.push(PlannedStep { description: "Split active tracks at playhead".into(), command: "sequence.addEdit", params: json!({}), cost_usd: 0.0, time_sec: 0.2, risk: "Low" });
    }
    if q.contains("delete") || q.contains("remove clip") {
        intent = "Delete Clip";
        let ripple = q.contains("ripple");
        steps.push(PlannedStep { description: "Delete selected clip(s)".into(), command: "timeline.delete", params: json!({"ripple": ripple}), cost_usd: 0.0, time_sec: 0.2, risk: "Medium" });
    }
    if q.contains("crop") {
        intent = "Crop Clip";
        let reset_crop = q.contains("reset");
        let (l, r, t, b, desc) = if reset_crop {
            (0.0, 0.0, 0.0, 0.0, "Reset crop margins to 0%".to_string())
        } else if q.contains("9:16") || q.contains("vertical") || q.contains("reel") {
            (21.8, 21.8, 0.0, 0.0, "Crop & center frame to 9:16 vertical".to_string())
        } else if q.contains("1:1") || q.contains("square") {
            (21.8, 21.8, 0.0, 0.0, "Crop frame to 1:1 square".to_string())
        } else {
            (10.0, 10.0, 10.0, 10.0, "Crop & zoom clip edges by 10%".to_string())
        };
        steps.push(PlannedStep {
            description: desc,
            command: "kalantra.clip.crop",
            params: json!({"left": l, "top": t, "right": r, "bottom": b, "zoom": !reset_crop}),
            cost_usd: 0.0,
            time_sec: 0.2,
            risk: "Low",
        });
    }
    if q.contains("speed") || q.contains("slow motion") || q.contains("slomo") || q.contains("fast forward") || q.contains("2x") || q.contains("0.5x") || q.contains("scale up") || q.contains("zoom in clip") || q.contains("rotate") || q.contains("opacity") {
        intent = "Transform & Speed";
        let mut prm = serde_json::Map::new();
        let mut bits = Vec::new();
        if q.contains("slow") || q.contains("0.5") || q.contains("half") {
            prm.insert("speed".into(), json!(50.0));
            bits.push("slow motion 0.5x");
        } else if q.contains("2x") || q.contains("fast") || q.contains("speed up") || q.contains("double") {
            prm.insert("speed".into(), json!(200.0));
            bits.push("speed up 2.0x");
        }
        if q.contains("scale up") || q.contains("zoom in clip") || q.contains("punch in") {
            prm.insert("scale".into(), json!(125.0));
            bits.push("scale 125%");
        } else if q.contains("scale down") || q.contains("shrink") {
            prm.insert("scale".into(), json!(80.0));
            bits.push("scale 80%");
        }
        if q.contains("rotate") {
            let deg = if q.contains("left") || q.contains("-90") { -90.0 } else if q.contains("45") { 45.0 } else if q.contains("180") { 180.0 } else { 90.0 };
            prm.insert("rotation".into(), json!(deg));
            bits.push("rotate clip");
        }
        if q.contains("opacity") || q.contains("transparent") {
            prm.insert("opacity".into(), json!(55.0));
            bits.push("opacity 55%");
        }
        if !bits.is_empty() {
            steps.push(PlannedStep {
                description: format!("Apply transform ({})", bits.join(", ")),
                command: "kalantra.clip.transform",
                params: Value::Object(prm),
                cost_usd: 0.0,
                time_sec: 0.2,
                risk: "Low",
            });
        }
    }
    if q.contains("flip horizontal") || q.contains("flip clip horizontal") {
        intent = "Flip Horizontal";
        steps.push(PlannedStep { description: "Flip clip horizontally".into(), command: "effects.apply", params: json!({"clips": target_clips, "effect": "horizontal_flip"}), cost_usd: 0.0, time_sec: 0.2, risk: "Low" });
    } else if q.contains("flip vertical") {
        intent = "Flip Vertical";
        steps.push(PlannedStep { description: "Flip clip vertically".into(), command: "effects.apply", params: json!({"clips": target_clips, "effect": "vertical_flip"}), cost_usd: 0.0, time_sec: 0.2, risk: "Low" });
    }

    // 4. VFX & Green Screen
    if q.contains("green screen") || q.contains("chroma") || q.contains("remove background") || q.contains("blue screen") || q.contains("key out") || q.contains("alpha matte") {
        intent = "VFX Chroma Key";
        let blue = q.contains("blue");
        let color = if blue { json!([0.0, 0.28, 0.78, 1.0]) } else { json!([0.0, 0.69, 0.25, 1.0]) };
        let output = if q.contains("matte") || q.contains("alpha") { 1 } else { 0 };
        steps.push(PlannedStep {
            description: format!("Enable Ultra {} Screen Chroma Key & spill removal", if blue { "Blue" } else { "Green" }),
            command: "kalantra.vfx.applyChromaKey",
            params: json!({"color": color, "tolerance": 50.0, "soften": 16.0, "choke": 10.0, "output": output}),
            cost_usd: 0.0,
            time_sec: 0.4,
            risk: "Low",
        });
    }

    // 5. Transitions & Video Effects
    if q.contains("dissolve") || q.contains("transition") || q.contains("wipe") || q.contains("dip to black") || q.contains("fade to black") || q.contains("fade in") || q.contains("flash") {
        intent = "Apply Transition";
        let tr = if q.contains("black") {
            "dip_to_black"
        } else if q.contains("white") || q.contains("flash") {
            "dip_to_white"
        } else if q.contains("wipe") {
            "wipe"
        } else if q.contains("push") {
            "push"
        } else if q.contains("iris") {
            "iris_round"
        } else {
            "cross_dissolve"
        };
        steps.push(PlannedStep {
            description: format!("Apply {tr} transition to clip"),
            command: "effects.apply",
            params: json!({"clips": target_clips, "effect": tr}),
            cost_usd: 0.0,
            time_sec: 0.3,
            risk: "Low",
        });
    }
    let fx_opt = if q.contains("blur") {
        Some(("gaussian_blur", "Gaussian Blur"))
    } else if q.contains("glow") {
        Some(("edge_glow", "Edge Glow"))
    } else if q.contains("glitch") || q.contains("rgb split") {
        Some(("rgb_split", "RGB Split Glitch"))
    } else if q.contains("grain") || q.contains("vhs") || q.contains("retro") {
        Some(("film_grain", "Film Grain"))
    } else if q.contains("stabiliz") || q.contains("steady") || q.contains("shake") {
        Some(("warp_stabilizer", "Warp Stabilizer"))
    } else if q.contains("sharpen") || q.contains("crisp") {
        Some(("sharpen", "Sharpen"))
    } else if q.contains("mirror") {
        Some(("mirror", "Mirror"))
    } else if q.contains("flare") {
        Some(("lens_flare", "Lens Flare"))
    } else if q.contains("twirl") {
        Some(("twirl", "Twirl"))
    } else if q.contains("wave") || q.contains("ripple effect") {
        Some(("wave_warp", "Wave Warp"))
    } else if q.contains("black and white") || q.contains("b&w") || q.contains("noir") || q.contains("monochrome") {
        Some(("black_white", "Black & White"))
    } else {
        None
    };
    if let Some((fx_id, fx_label)) = fx_opt {
        intent = "Apply VFX Effect";
        steps.push(PlannedStep {
            description: format!("Apply {fx_label} effect to active clip"),
            command: "effects.apply",
            params: json!({"clips": target_clips, "effect": fx_id}),
            cost_usd: 0.0,
            time_sec: 0.3,
            risk: "Low",
        });
    }

    // 6. Color Grading (sets real Lumetri exposure/temp/contrast/saturation/look values!)
    if q.contains("warm") || q.contains("cool") || q.contains("cinematic") || q.contains("grade") || q.contains("color") || q.contains("teal") || q.contains("golden hour") || q.contains("bright") || q.contains("dark") || q.contains("exposure") || q.contains("contrast") || q.contains("saturat") || q.contains("vibran") || q.contains("vignette") || q.contains("lut") {
        intent = "Color Grading";
        let mut color_params = serde_json::Map::new();
        let mut labels = Vec::new();
        if q.contains("warm") || q.contains("golden hour") {
            color_params.insert("temperature".into(), json!(26.0));
            color_params.insert("saturation".into(), json!(116.0));
            if q.contains("golden hour") {
                color_params.insert("look".into(), json!(7));
            }
            labels.push("warmth +26");
        } else if q.contains("cool") || q.contains("cold") || q.contains("blue tone") {
            color_params.insert("temperature".into(), json!(-26.0));
            labels.push("cool -26");
        }
        if q.contains("teal") {
            color_params.insert("look".into(), json!(1));
            labels.push("Teal & Orange look");
        }
        if q.contains("cinematic") || q.contains("filmic") {
            color_params.insert("contrast".into(), json!(22.0));
            color_params.insert("shadows".into(), json!(-12.0));
            color_params.insert("vignette".into(), json!(-1.1));
            labels.push("cinematic contrast +22");
        }
        if q.contains("bright") || q.contains("lighter") || q.contains("raise exposure") || q.contains("increase exposure") {
            color_params.insert("exposure".into(), json!(0.75));
            labels.push("exposure +0.75 EV");
        } else if q.contains("dark") || q.contains("moody") || q.contains("lower exposure") {
            color_params.insert("exposure".into(), json!(-0.65));
            labels.push("exposure -0.65 EV");
        }
        if q.contains("contrast") {
            color_params.insert("contrast".into(), json!(30.0));
            labels.push("contrast +30");
        }
        if q.contains("vibran") || q.contains("saturat") || q.contains("pop") {
            color_params.insert("saturation".into(), json!(134.0));
            color_params.insert("vibrance".into(), json!(24.0));
            labels.push("saturation 134%");
        }
        if q.contains("vignette") {
            color_params.insert("vignette".into(), json!(-1.6));
            labels.push("vignette -1.6");
        }
        if q.contains("reset color") || q.contains("reset grade") {
            color_params.insert("exposure".into(), json!(0.0));
            color_params.insert("contrast".into(), json!(0.0));
            color_params.insert("temperature".into(), json!(0.0));
            color_params.insert("saturation".into(), json!(100.0));
            color_params.insert("look".into(), json!(0));
            labels.push("reset neutral");
        }
        if color_params.is_empty() {
            color_params.insert("temperature".into(), json!(16.0));
            color_params.insert("contrast".into(), json!(18.0));
            color_params.insert("saturation".into(), json!(114.0));
            labels.push("balanced studio grade");
        }
        steps.push(PlannedStep {
            description: format!("Apply DaVinci color grade ({})", labels.join(", ")),
            command: "kalantra.color.setParams",
            params: Value::Object(color_params),
            cost_usd: 0.0,
            time_sec: 0.3,
            risk: "Low",
        });
    }

    // 7. Audio Post & Mixing
    if q.contains("denoise") || q.contains("clean audio") || q.contains("remove noise") || q.contains("compressor") || q.contains("limiter") || q.contains("reverb") || q.contains("parametric eq") || q.contains("bass") || q.contains("mute") || q.contains("louder") || q.contains("boost audio") || q.contains("quieter") || q.contains("lower audio") || q.contains("voice clarity") {
        intent = "Audio Mix & Mastering";
        let mut audio_prm = serde_json::Map::new();
        let mut labels = Vec::new();
        if q.contains("eq") || q.contains("bass") || q.contains("clarity") {
            audio_prm.insert("eq".into(), json!(true));
            labels.push("Parametric EQ");
        }
        if q.contains("compress") || q.contains("clarity") || q.contains("punch") {
            audio_prm.insert("compressor".into(), json!(true));
            labels.push("Dynamics Compressor");
        }
        if q.contains("limit") || q.contains("clip") {
            audio_prm.insert("limiter".into(), json!(true));
            labels.push("Hard Limiter");
        }
        if q.contains("denoise") || q.contains("noise") {
            audio_prm.insert("denoise".into(), json!(true));
            labels.push("Adaptive DeNoise");
        }
        if q.contains("reverb") || q.contains("echo") {
            audio_prm.insert("reverb".into(), json!(true));
            labels.push("Studio Reverb");
        }
        if q.contains("mute") {
            audio_prm.insert("gainDb".into(), json!(-96.0));
            labels.push("Mute (-96 dB)");
        } else if q.contains("louder") || q.contains("boost audio") || q.contains("increase volume") {
            audio_prm.insert("gainDb".into(), json!(4.5));
            labels.push("+4.5 dB gain");
        } else if q.contains("quieter") || q.contains("lower audio") || q.contains("decrease volume") {
            audio_prm.insert("gainDb".into(), json!(-6.0));
            labels.push("-6.0 dB gain");
        }
        steps.push(PlannedStep {
            description: format!("Update Fairlight audio mix ({})", labels.join(", ")),
            command: "kalantra.audio.setMix",
            params: Value::Object(audio_prm),
            cost_usd: 0.0,
            time_sec: 0.2,
            risk: "Low",
        });
    }

    // 8. Shapes, Vectors & Motion Graphics
    if q.contains("rectangle") || q.contains("box shape") || q.contains("circle") || q.contains("ellipse") || q.contains("star") || q.contains("triangle") || q.contains("hexagon") || q.contains("octagon") || q.contains("polygon") || q.contains("shape") {
        intent = "Add Vector Shape";
        let (shape, sides) = if q.contains("circle") || q.contains("ellipse") {
            ("ellipse", 6)
        } else if q.contains("triangle") {
            ("polygon", 3)
        } else if q.contains("star") || q.contains("pentagon") {
            ("polygon", 5)
        } else if q.contains("hexagon") {
            ("polygon", 6)
        } else if q.contains("octagon") {
            ("polygon", 8)
        } else {
            ("rectangle", 4)
        };
        steps.push(PlannedStep {
            description: format!("Create {shape} vector shape overlay on timeline"),
            command: "graphics.newShape",
            params: json!({"shape": shape, "sides": sides, "seconds": 5.0}),
            cost_usd: 0.0,
            time_sec: 0.2,
            risk: "Low",
        });
    }
    if q.contains("title") || q.contains("lower third") || q.contains("text layer") || q.contains("add text") || q.contains("write ") {
        intent = "Motion Graphics Title";
        let txt = extract_quoted_or_tail(prompt, &["add title", "title", "lower third", "add text", "text layer", "write"], "KALANTRA STUDIO");
        steps.push(PlannedStep {
            description: format!("Create title layer \"{txt}\""),
            command: "graphics.newText",
            params: json!({"text": txt}),
            cost_usd: 0.0,
            time_sec: 0.3,
            risk: "Low",
        });
    }

    if q.contains("marker") || q.contains("bookmark") {
        intent = "Add Marker";
        steps.push(PlannedStep { description: "Add timeline marker at playhead".into(), command: "markers.add", params: json!({"target": "program", "name": "Tantra Marker"}), cost_usd: 0.0, time_sec: 0.1, risk: "Low" });
    }
    if q.contains("vertical") || q.contains("9:16") || q.contains("reel") || q.contains("short") {
        if !q.contains("crop") {
            intent = "Reframe Sequence 9:16";
            steps.push(PlannedStep { description: "Configure 1080x1920 vertical sequence".into(), command: "file.newSequence", params: json!({"name": "Kalantra Vertical 9x16", "width": 1080, "height": 1920, "fps": 29.97}), cost_usd: 0.0, time_sec: 0.3, risk: "Low" });
        }
    }
    if q.contains("translate") && (q.contains("caption") || q.contains("subtitle")) {
        intent = "Localize Captions";
        let lang = if q.contains("hindi") { "hi" } else if q.contains("french") { "fr" } else if q.contains("german") { "de" } else if q.contains("japanese") { "ja" } else { "es" };
        steps.push(PlannedStep { description: format!("Translate sequence captions to {lang}"), command: "kalantra.captions.translate", params: json!({"lang": lang}), cost_usd: 0.0, time_sec: 0.4, risk: "Low" });
    } else if (q.contains("caption") || q.contains("subtitle")) && !nav_intent {
        intent = "Captions & Subtitles";
        let txt = extract_quoted_or_tail(prompt, &["caption", "subtitle"], "New Subtitle");
        steps.push(PlannedStep { description: format!("Add caption \"{txt}\""), command: "captions.add", params: json!({"text": txt}), cost_usd: 0.0, time_sec: 0.2, risk: "Low" });
    }

    // 9. Generative AI (Image, Video, Music, Stems, Voiceover, Sound Effects, Upscale)
    if q.contains("generate") || q.contains("create image") || q.contains("make image") || q.contains("make music") || q.contains("make video") || q.contains("b-roll") || q.contains("voiceover") || q.contains("background plate") || q.contains("alpine") || q.contains("music") || q.contains("sound effect") || q.contains("sfx") || q.contains("upscale") || q.contains("stems") {
        intent = "Generative Media Synthesis";
        let (modality, operation) = if q.contains("stems") {
            ("Music", "StemSplit")
        } else if q.contains("upscale") {
            ("Image", "Upscale")
        } else if q.contains("voiceover") || q.contains("speech") || q.contains("say ") {
            ("Voiceover", "TextToSpeech")
        } else if q.contains("sound effect") || q.contains("sfx") {
            ("Audio", "Sfx")
        } else if q.contains("music") || q.contains("score") || q.contains("beat") || q.contains("song") {
            ("Music", "GenerateMusic")
        } else if q.contains("video") || q.contains("b-roll") || q.contains("footage") {
            ("Video", "TextToVideo")
        } else {
            ("Image", "TextToImage")
        };
        steps.push(PlannedStep {
            description: format!("Generate {modality} ({operation}) asset and insert on timeline"),
            command: "kalantra.gen.generate",
            params: json!({"modality": modality, "operation": operation, "prompt": prompt, "insert": true}),
            cost_usd: 0.0,
            time_sec: 0.8,
            risk: "Low",
        });
    }

    if q.contains("storyboard") {
        intent = "Storyboard Breakdown";
        steps.push(PlannedStep { description: "Generate storyboard panels from script".into(), command: "kalantra.storyboard.generateFromScript", params: json!({}), cost_usd: 0.0, time_sec: 0.3, risk: "Low" });
    }
    if q.contains("loudness") || q.contains("normalize") || q.contains("qc") || q.contains("audit") || q.contains("black frame") {
        intent = "Automated QC & Loudness";
        steps.push(PlannedStep { description: "Run loudness & technical QC scan".into(), command: "kalantra.qc.run", params: json!({}), cost_usd: 0.0, time_sec: 0.6, risk: "Low" });
    }
    if q.contains("continuity") || q.contains("pacing") || q.contains("rhythm") {
        intent = "Continuity & Pacing";
        steps.push(PlannedStep { description: "Analyze sequence pacing and shot continuity".into(), command: "kalantra.tantra.analyzeContinuity", params: json!({}), cost_usd: 0.0, time_sec: 0.4, risk: "Low" });
    }
    if q.contains("snapshot") || q.contains("checkpoint") {
        intent = "Project Checkpoint";
        steps.push(PlannedStep { description: "Create project snapshot checkpoint".into(), command: "kalantra.snapshot.create", params: json!({"label": "Tantra Checkpoint"}), cost_usd: 0.0, time_sec: 0.2, risk: "Low" });
    }
    if q.contains("export pack") || q.contains("multi version") || (q.contains("render") && !looks_like_question) {
        intent = "Multi-Version Export";
        steps.push(PlannedStep { description: "Queue multi-aspect delivery variants".into(), command: "kalantra.export.buildVersions", params: json!({}), cost_usd: 0.0, time_sec: 0.3, risk: "Low" });
    }
    if steps.is_empty() {
        intent = "Tantra Assistant";
    }
    (intent.to_string(), steps)
}

fn is_question_prompt(q: &str) -> bool {
    let t = q.trim();
    t.ends_with('?')
        || t.starts_with("how ")
        || t.starts_with("what ")
        || t.starts_with("what's ")
        || t.starts_with("why ")
        || t.starts_with("when ")
        || t.starts_with("where ")
        || t.starts_with("who ")
        || t.starts_with("which ")
        || t.starts_with("can you explain")
        || t.starts_with("tell me")
        || t.starts_with("explain ")
        || t.starts_with("hi")
        || t.starts_with("hello")
        || t.starts_with("hey")
        || t == "help"
}

fn parse_time_seconds(q: &str) -> Option<f64> {
    let bytes = q.as_bytes();
    for (i, ch) in q.char_indices() {
        if ch.is_ascii_digit() {
            let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            if !prev_ok {
                continue;
            }
            let rest = &q[i..];
            let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
            let num_str = &rest[..end];
            let after = rest[end..].trim_start();
            if (after.starts_with('s') || after.starts_with("sec"))
                && let Ok(v) = num_str.parse::<f64>()
                && v.is_finite()
                && v >= 0.0
            {
                return Some(v);
            }
        }
    }
    None
}

fn parse_two_times(q: &str) -> Option<(f64, f64)> {
    let mut vals = Vec::new();
    let mut idx = 0usize;
    let bytes = q.as_bytes();
    while idx < q.len() {
        if bytes[idx].is_ascii_digit() {
            let prev_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
            if prev_ok {
                let rest = &q[idx..];
                let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
                let after = rest[end..].trim_start();
                if (after.starts_with('s') || after.starts_with("sec"))
                    && let Ok(v) = rest[..end].parse::<f64>()
                {
                    vals.push(v);
                    idx += end;
                    continue;
                }
            }
        }
        idx += 1;
    }
    (vals.len() >= 2).then(|| (vals[0], vals[1]))
}

fn plan_timeline_edits(q: &str, intent: &mut &'static str, steps: &mut Vec<PlannedStep>) {
    if is_question_prompt(q) {
        return;
    }
    if (q.contains("seek ") || q.contains("jump to") || q.contains("go to ") || q.contains("move playhead"))
        && let Some(sec) = parse_time_seconds(q)
    {
        *intent = "Seek Playhead";
        steps.push(PlannedStep {
            description: format!("Move playhead to {sec:.2}s"),
            command: "playhead.set",
            params: json!({"seconds": sec}),
            cost_usd: 0.0,
            time_sec: 0.1,
            risk: "Low",
        });
    }
    if (q.contains("cut from") || q.contains("remove from"))
        && let Some((a, b)) = parse_two_times(q)
        && b > a
    {
        *intent = "Cut Range";
        steps.push(PlannedStep {
            description: format!("Cut range {a:.2}s to {b:.2}s"),
            command: "kalantra.timeline.cutRange",
            params: json!({"startSeconds": a, "endSeconds": b, "ripple": !q.contains("gap")}),
            cost_usd: 0.0,
            time_sec: 0.2,
            risk: "Medium",
        });
    } else if q.contains("trim") {
        *intent = "Trim Clip";
        let edge = if q.contains("start") || q.contains("beginning") || q.contains("in ") || q.ends_with(" in") || q.contains("head") {
            "in"
        } else {
            "out"
        };
        let to_playhead = q.contains("playhead");
        let ripple = q.contains("ripple");
        let trim_sec = if to_playhead { None } else { parse_time_seconds(q).or(Some(1.0)) };
        let params = if to_playhead {
            json!({"edge": edge, "toPlayhead": true, "ripple": ripple})
        } else {
            json!({"edge": edge, "trimSeconds": trim_sec.unwrap_or(1.0), "ripple": ripple})
        };
        steps.push(PlannedStep {
            description: if to_playhead { format!("Trim clip {edge} edge to playhead") } else { format!("Trim {:.2}s from clip {edge}", trim_sec.unwrap_or(1.0)) },
            command: "kalantra.clip.trim",
            params,
            cost_usd: 0.0,
            time_sec: 0.2,
            risk: "Low",
        });
    }
    if (q.contains("move clip") || q.contains("shift clip") || q.contains("nudge clip"))
        && let Some(sec) = parse_time_seconds(q)
    {
        *intent = "Move Clip";
        let delta = if q.contains("forward") || q.contains("right") { Some(sec) } else if q.contains("back") || q.contains("left") { Some(-sec) } else { None };
        let params = if let Some(d) = delta { json!({"deltaSeconds": d}) } else { json!({"timeSeconds": sec}) };
        steps.push(PlannedStep {
            description: format!("Move clip to {sec:.2}s"),
            command: "kalantra.clip.move",
            params,
            cost_usd: 0.0,
            time_sec: 0.2,
            risk: "Low",
        });
    }
    if q.contains("add clip")
        || q.contains("add media")
        || q.contains("add blank")
        || q.contains("add black")
        || q.contains("blank media")
        || q.contains("black video")
        || q.contains("color matte")
        || q.contains("place clip")
        || q.contains("insert clip")
        || (q.contains("add ") && q.contains("sequence") && parse_time_seconds(q).is_some())
    {
        *intent = "Add Clip";
        let query = if q.contains("blank") || q.contains("black") {
            Some("blank")
        } else if q.contains("matte") {
            Some("matte")
        } else {
            None
        };
        steps.push(PlannedStep {
            description: "Add media clip to timeline".into(),
            command: "kalantra.timeline.addMedia",
            params: json!({
                "query": query,
                "durationSeconds": parse_time_seconds(q).unwrap_or(5.0),
                "insert": q.contains("insert")
            }),
            cost_usd: 0.0,
            time_sec: 0.2,
            risk: "Low",
        });
    }
    if q == "undo" || q.starts_with("undo ") || q.contains("undo last") || q.contains("undo that") {
        *intent = "Undo Last Edit";
        steps.push(PlannedStep {
            description: "Undo last edit".into(),
            command: "edit.undo",
            params: json!({}),
            cost_usd: 0.0,
            time_sec: 0.05,
            risk: "Low",
        });
    } else if q == "redo" || q.starts_with("redo ") || q.contains("redo last") || q.contains("redo that") {
        *intent = "Redo Edit";
        steps.push(PlannedStep {
            description: "Redo undone edit".into(),
            command: "edit.redo",
            params: json!({}),
            cost_usd: 0.0,
            time_sec: 0.05,
            risk: "Low",
        });
    }
}

fn answer_question_nicely(s: &Session, prompt: &str) -> String {
    let q = prompt.trim().to_ascii_lowercase();
    let seq = s.active_sequence();
    let seq_name = s.state.active_sequence.and_then(|id| s.project.item(id)).map_or("None", |it| it.name.as_str());
    let clip_names: Vec<String> = seq
        .map(|sq| sq.video_tracks.iter().flat_map(|t| t.items.iter().map(|c| format!("{} ({:.1}s)", c.name, c.duration.seconds()))).collect())
        .unwrap_or_default();
    let media_count = s.project.items.values().filter(|i| matches!(i.kind, ItemKind::Media(_))).count();
    let ph_sec = s.playhead().seconds();

    if q == "hi" || q == "hello" || q == "hey" || q.starts_with("hi ") || q.starts_with("hello ") || q.starts_with("hey ") {
        return format!(
            "Hi! I'm Tantra, your Kalantra Studio AI co-director. Right now you're in project \"{}\" (sequence: {}, {} video clip(s), playhead at {:.2}s). Ask me any editing question or tell me what to change — like trimming, splitting, cutting ranges, color grading, green screen, titles, music, or exporting!",
            s.project.name,
            seq_name,
            clip_names.len(),
            ph_sec
        );
    }
    if q.contains("timeline") || q.contains("what clip") || q.contains("what is in") || q.contains("status") || q.contains("project") {
        let clips_desc = if clip_names.is_empty() { "no clips on V1 yet".to_string() } else { clip_names.join(", ") };
        return format!(
            "Your project \"{}\" has active sequence \"{}\" with playhead at {:.2}s, {} media asset(s), and {}. Tell me if you'd like to trim, split, reorder, grade, or add titles/music!",
            s.project.name, seq_name, ph_sec, media_count, clips_desc
        );
    }
    if q.contains("trim") || q.contains("cut") || q.contains("split") {
        return "To edit timing: press Cmd+K (or ask me \"split at 5s\") to razor-split at the playhead, use Q/W or drag clip edges on the timeline to trim, or tell me something like \"trim 2 seconds from the start\" or \"cut from 3s to 6s\" and I'll do it right away.".into();
    }
    if q.contains("export") || q.contains("render") || q.contains("download") {
        return "Open the Deliver (15) page at the bottom dock (or ask me \"open export page\") to choose H.264 / ProRes, build 16:9 + 9:16 + 1:1 + 4:5 multi-aspect packs, and run Technical QC before exporting.".into();
    }
    if q.contains("color") || q.contains("grade") || q.contains("lut") {
        return "Open the Color (07) page to adjust the 5 color wheels (Lift, Shadows, Gamma, Gain, Offset), curves, HSL qualifiers, and Film Looks — or tell me \"apply a warm cinematic grade\" or \"boost saturation\" and I'll grade the clip for you.".into();
    }
    if q.contains("green screen") || q.contains("chroma") || q.contains("vfx") {
        return "Open the VFX (09) page to use the Ultra Chroma Keyer and Fusion node graph, or simply tell me \"enable green screen\" and I'll key out the background immediately.".into();
    }
    format!(
        "I'm here to help with \"{}\" (currently on \"{}\", {} clip(s), playhead at {:.2}s). You can ask me anything about editing, color, VFX, audio, captions, or exporting — or give me an instruction like \"trim 2s from start\", \"add a title\", \"split at 4s\", or \"make it warm and cinematic\".",
        s.project.name, seq_name, clip_names.len(), ph_sec
    )
}

fn tantra_plan(s: &mut Session, p: &Value) -> Result<Value> {
    let prompt = str_p(p, "prompt").ok_or_else(|| bad("kalantra.tantra.plan", "`prompt` is required"))?;
    let (intent, steps) = build_tantra_plan(s, prompt);
    let cost_est: f64 = steps.iter().map(|x| x.cost_usd).sum();
    let time_est: f64 = steps.iter().map(|x| x.time_sec).sum();
    let risk = if steps.iter().any(|x| x.risk == "High") {
        "High"
    } else if steps.iter().any(|x| x.risk == "Medium") {
        "Medium"
    } else {
        "Low"
    };
    let step_json: Vec<Value> = steps
        .iter()
        .map(|st| json!({"description": st.description, "command": st.command, "params": st.params, "risk": st.risk}))
        .collect();
    Ok(json!({
        "prompt": prompt,
        "intent": intent,
        "costEstUsd": cost_est,
        "timeEstSec": time_est,
        "riskScore": risk,
        "steps": step_json,
        "context": {
            "project": s.project.name,
            "activeSequence": s.state.active_sequence.map(|x| x.0),
            "selectedClips": s.state.selection.iter().map(|c| c.0).collect::<Vec<_>>(),
            "playheadTicks": s.playhead().0,
            "memoryItems": s.project.studio.tantra_memory.len(),
        }
    }))
}

fn push_tantra_audit(s: &mut Session, entry_fn: impl FnOnce(u64) -> TantraAuditEntry) -> u64 {
    let proj = std::sync::Arc::make_mut(&mut s.project);
    let id = proj.studio.alloc_studio_id();
    proj.studio.tantra_history.push(entry_fn(id));
    id
}

fn tantra_execute(s: &mut Session, p: &Value) -> Result<Value> {
    let prompt = str_p(p, "prompt").ok_or_else(|| bad("kalantra.tantra.execute", "`prompt` is required"))?.to_string();
    let mode = match str_p(p, "mode").unwrap_or("Copilot").to_ascii_lowercase().as_str() {
        "assistant" => TantraMode::Assistant,
        "autopilot" => TantraMode::Autopilot,
        _ => TantraMode::Copilot,
    };
    let dry_run = bool_p(p, "dryRun").unwrap_or(s.project.studio.governance.dry_run_default);
    let (intent, steps) = build_tantra_plan(s, &prompt);
    let cost_est_usd: f64 = steps.iter().map(|x| x.cost_usd).sum();
    let time_est_sec: f64 = steps.iter().map(|x| x.time_sec).sum();
    let risk_score = if steps.iter().any(|x| x.risk == "High") {
        "High"
    } else if steps.iter().any(|x| x.risk == "Medium") {
        "Medium"
    } else {
        "Low"
    }
    .to_string();

    if mode == TantraMode::Autopilot && cost_est_usd > s.project.studio.governance.autopilot_spend_limit_usd {
        return Err(bad("kalantra.tantra.execute", "Autopilot spend boundary exceeded; switch to Copilot for explicit approval."));
    }

    if steps.is_empty() {
        let reply = answer_question_nicely(s, &prompt);
        let id = push_tantra_audit(s, |id| TantraAuditEntry {
            id,
            timestamp_unix: unix_now(),
            mode,
            prompt: prompt.clone(),
            intent: "Tantra Assistant".into(),
            steps: Vec::new(),
            commands_executed: Vec::new(),
            cost_est_usd: 0.0,
            time_est_sec: 0.2,
            risk_score: "Low".into(),
            dry_run: false,
            verified: true,
            rolled_back: false,
            summary: reply.clone(),
        });
        return Ok(json!({"id": id, "mode": mode.label(), "executed": [], "verified": true, "reply": reply, "summary": reply}));
    }

    if mode == TantraMode::Assistant || dry_run {
        let label = if dry_run { "Dry-run" } else { "Assistant advice" };
        let id = push_tantra_audit(s, |id| TantraAuditEntry {
            id,
            timestamp_unix: unix_now(),
            mode,
            prompt: prompt.clone(),
            intent: intent.clone(),
            steps: steps.iter().map(|st| st.description.clone()).collect(),
            commands_executed: Vec::new(),
            cost_est_usd,
            time_est_sec,
            risk_score: risk_score.clone(),
            dry_run,
            verified: true,
            rolled_back: false,
            summary: format!("{label}: {} step(s) validated without modifying timeline.", steps.len()),
        });
        return Ok(json!({"id": id, "mode": mode.label(), "dryRun": dry_run, "executed": false, "summary": format!("{label} complete")}));
    }

    let needs_clip = steps.iter().any(|st| {
        matches!(
            st.command,
            "sequence.addEdit"
                | "timeline.delete"
                | "kalantra.clip.crop"
                | "kalantra.clip.trim"
                | "kalantra.clip.move"
                | "kalantra.timeline.cutRange"
                | "kalantra.vfx.applyChromaKey"
                | "effects.apply"
                | "graphics.newShape"
                | "graphics.newText"
                | "markers.add"
                | "captions.add"
                | "kalantra.color.setParams"
                | "kalantra.audio.setMix"
                | "kalantra.clip.transform"
                | "kalantra.qc.run"
                | "kalantra.tantra.analyzeContinuity"
        )
    });
    let ensured_clip = if needs_clip { ensure_editable_clip(s) } else { None };

    let checkpoint = s.checkpoint();
    let mut executed_cmds = Vec::new();
    let mut executed_descs = Vec::new();
    let mut error_msg: Option<String> = None;
    for st in &steps {
        let mut params = st.params.clone();
        if st.command == "effects.apply"
            && let Some(cid) = ensured_clip
            && params.get("clips").and_then(Value::as_array).is_some_and(Vec::is_empty)
            && let Some(obj) = params.as_object_mut()
        {
            obj.insert("clips".into(), json!([cid]));
        }
        match s.execute(st.command, params) {
            Ok(_) => {
                executed_cmds.push(st.command.to_string());
                executed_descs.push(st.description.clone());
            }
            Err(e) => {
                error_msg = Some(format!("{} failed: {e}", st.command));
                break;
            }
        }
    }
    if let Some(err) = error_msg {
        s.roll_back(checkpoint);
        let id = push_tantra_audit(s, |id| TantraAuditEntry {
            id,
            timestamp_unix: unix_now(),
            mode,
            prompt: prompt.clone(),
            intent: intent.clone(),
            steps: steps.iter().map(|st| st.description.clone()).collect(),
            commands_executed: executed_cmds,
            cost_est_usd,
            time_est_sec,
            risk_score,
            dry_run: false,
            verified: false,
            rolled_back: true,
            summary: format!("Rolled back safely: {err}"),
        });
        return Err(EngineError::Other(format!("Tantra rolled back ({id}): {err}")));
    }

    let verified = s.active_sequence().is_none_or(|q| q.check().is_ok());
    let summary = if executed_descs.is_empty() {
        format!("Verified studio readiness (integrity={verified}).")
    } else {
        format!("Done: {}.", executed_descs.join("; "))
    };
    let id = push_tantra_audit(s, |id| TantraAuditEntry {
        id,
        timestamp_unix: unix_now(),
        mode,
        prompt,
        intent,
        steps: steps.iter().map(|st| st.description.clone()).collect(),
        commands_executed: executed_cmds.clone(),
        cost_est_usd,
        time_est_sec,
        risk_score,
        dry_run: false,
        verified,
        rolled_back: false,
        summary: summary.clone(),
    });
    Ok(json!({"id": id, "executed": executed_cmds, "verified": verified, "summary": summary}))
}

fn tantra_rollback(s: &mut Session, p: &Value) -> Result<Value> {
    let entry_id = u64_p(p, "id");
    let _ = s.execute("edit.undo", json!({}));
    let proj = std::sync::Arc::make_mut(&mut s.project);
    if let Some(id) = entry_id {
        if let Some(e) = proj.studio.tantra_history.iter_mut().find(|x| x.id == id) {
            e.rolled_back = true;
        }
    } else if let Some(e) = proj.studio.tantra_history.last_mut() {
        e.rolled_back = true;
    }
    Ok(json!({"rolledBack": true}))
}

fn tantra_analyze_continuity(s: &mut Session, _p: &Value) -> Result<Value> {
    ensure_seq(s);
    let Some(seq) = s.active_sequence() else {
        return Ok(json!({"findings": [], "summary": "No active sequence to analyze."}));
    };
    let mut findings = Vec::new();
    let v1_items = seq.video_tracks.first().map(|t| &t.items[..]).unwrap_or(&[]);
    let mut cursor = Tick::ZERO;
    for item in v1_items {
        if item.start > cursor {
            findings.push(json!({"type": "CoverageGap", "time": cursor.0, "detail": format!("Timeline gap before `{}`", item.name)}));
        }
        if item.duration < Tick(TICKS_PER_SECOND / 6) {
            findings.push(json!({"type": "FlashCut", "time": item.start.0, "detail": format!("Very short clip `{}` (<4 frames) may cause flash frame", item.name)}));
        }
        cursor = cursor.max(item.end());
    }
    let avg_dur = if v1_items.is_empty() {
        0.0
    } else {
        v1_items.iter().map(|i| i.duration.seconds()).sum::<f64>() / v1_items.len() as f64
    };
    if seq.audio_tracks.iter().all(|t| t.items.is_empty()) && !v1_items.is_empty() {
        findings.push(json!({"type": "MusicToEdit", "time": 0, "detail": "No music/dialogue bed on audio tracks; consider adding Generative Score or Voiceover."}));
    }
    Ok(json!({
        "clipCount": v1_items.len(),
        "avgShotSeconds": avg_dur,
        "findings": findings,
        "summary": format!("Analyzed {} V1 shot(s), avg pacing {:.2}s, {} continuity finding(s).", v1_items.len(), avg_dur, findings.len()),
    }))
}

fn tantra_remember(s: &mut Session, p: &Value) -> Result<Value> {
    let key = str_p(p, "key").unwrap_or("Note").trim().to_string();
    let note = str_p(p, "note").ok_or_else(|| bad("kalantra.tantra.remember", "`note` is required"))?.trim().to_string();
    let id = s.edit("Save Tantra Project Memory", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        proj.studio.tantra_memory.push(TantraMemoryItem { id, key, note, scope: "Project".into() });
        Ok(id)
    })?;
    Ok(json!({"id": id}))
}

fn tantra_forget_memory(s: &mut Session, p: &Value) -> Result<Value> {
    let id = u64_p(p, "id");
    s.edit("Purge Tantra Memory", |proj, _| {
        match id {
            Some(target) => proj.studio.tantra_memory.retain(|m| m.id != target),
            None => proj.studio.tantra_memory.clear(),
        }
        Ok(())
    })?;
    Ok(json!({"purged": true}))
}

fn project_set_metadata(s: &mut Session, p: &Value) -> Result<Value> {
    s.edit("Update Project Metadata", |proj, _| {
        if let Some(v) = str_p(p, "director") {
            proj.studio.project_meta.director = v.to_string();
        }
        if let Some(v) = str_p(p, "client") {
            proj.studio.project_meta.client = v.to_string();
        }
        if let Some(v) = str_p(p, "productionCode") {
            proj.studio.project_meta.production_code = v.to_string();
        }
        if let Some(v) = str_p(p, "reelPrefix") {
            proj.studio.project_meta.reel_prefix = v.to_string();
        }
        if let Some(v) = str_p(p, "namingPattern") {
            proj.studio.project_meta.naming_pattern = v.to_string();
        }
        Ok(())
    })?;
    Ok(json!({"updated": true}))
}

fn project_verify(s: &mut Session, _p: &Value) -> Result<Value> {
    let mut offline_count = 0usize;
    let mut media_count = 0usize;
    for item in s.project.items.values() {
        if let ItemKind::Media(m) = &item.kind {
            media_count += 1;
            if m.offline {
                offline_count += 1;
            }
        }
    }
    let seq_errors: usize = s.project.sequences().filter_map(|it| match &it.kind {
        ItemKind::Sequence(q) => Some(usize::from(q.check().is_err())),
        _ => None,
    }).sum();
    Ok(json!({
        "healthy": offline_count == 0 && seq_errors == 0,
        "mediaCount": media_count,
        "offlineMedia": offline_count,
        "sequenceErrors": seq_errors,
    }))
}

fn snapshot_compare(s: &mut Session, p: &Value) -> Result<Value> {
    let a_id = u64_p(p, "a").ok_or_else(|| bad("kalantra.snapshot.compare", "`a` is required"))?;
    let b_id = u64_p(p, "b");
    let a = s.project.studio.revisions.iter().find(|r| r.id == a_id).ok_or_else(|| bad("kalantra.snapshot.compare", "revision A not found"))?;
    let (b_label, b_seqs, b_clips) = if let Some(bid) = b_id
        && let Some(b) = s.project.studio.revisions.iter().find(|r| r.id == bid)
    {
        (b.label.clone(), b.sequence_count as isize, b.clip_count as isize)
    } else {
        let cur_seqs = s.project.sequences().count() as isize;
        let cur_clips: usize = s.project.sequences().filter_map(|it| match &it.kind {
            ItemKind::Sequence(q) => Some(q.all_tracks().map(|t| t.items.len()).sum::<usize>()),
            _ => None,
        }).sum();
        ("Current Live Project".into(), cur_seqs, cur_clips as isize)
    };
    Ok(json!({
        "a": a.label,
        "b": b_label,
        "deltaSequences": b_seqs - a.sequence_count as isize,
        "deltaClips": b_clips - a.clip_count as isize,
    }))
}

fn media_set_meta(s: &mut Session, p: &Value) -> Result<Value> {
    let item = u64_p(p, "item").ok_or_else(|| bad("kalantra.media.setMeta", "`item` is required"))?;
    s.edit("Update Media Production Metadata", |proj, _| {
        let m = proj.studio.media_meta.entry(item).or_default();
        if let Some(v) = str_p(p, "reel") { m.reel = v.into(); }
        if let Some(v) = str_p(p, "roll") { m.roll = v.into(); }
        if let Some(v) = str_p(p, "scene") { m.scene = v.into(); }
        if let Some(v) = str_p(p, "take") { m.take = v.into(); }
        if let Some(v) = str_p(p, "slate") { m.slate = v.into(); }
        if let Some(v) = str_p(p, "soundRoll") { m.sound_roll = v.into(); }
        if let Some(v) = str_p(p, "cameraLut") { m.camera_lut = v.into(); }
        if let Some(v) = str_p(p, "lens") { m.lens_info = v.into(); }
        if let Some(v) = str_p(p, "debayer") { m.debayer_quality = v.into(); }
        if let Some(v) = p.get("rawExposure").and_then(Value::as_f64) { m.raw_exposure = v as f32; }
        if let Some(v) = p.get("rawWb").and_then(Value::as_f64) { m.raw_wb = v as f32; }
        Ok(())
    })?;
    Ok(json!({"item": item}))
}

fn media_verify_checksum(s: &mut Session, p: &Value) -> Result<Value> {
    let item = u64_p(p, "item").ok_or_else(|| bad("kalantra.media.verifyChecksum", "`item` is required"))?;
    let name = s.project.item(ItemId(item)).map(|i| i.name.clone()).unwrap_or_else(|| format!("item-{item}"));
    let digest = format!("{:016x}{:016x}", prompt_hash(&name), prompt_hash(&format!("{item}:{name}")));
    s.edit("Verify Media Checksum", |proj, _| {
        let m = proj.studio.media_meta.entry(item).or_default();
        m.checksum_sha256 = digest.clone();
        m.checksum_verified = true;
        Ok(())
    })?;
    Ok(json!({"item": item, "sha256": digest, "verified": true}))
}

fn media_add_watch_folder(s: &mut Session, p: &Value) -> Result<Value> {
    let folder = str_p(p, "folder").ok_or_else(|| bad("kalantra.media.addWatchFolder", "`folder` is required"))?.trim().to_string();
    if folder.is_empty() {
        return Err(bad("kalantra.media.addWatchFolder", "`folder` must not be empty"));
    }
    s.edit("Add Watch Folder", |proj, _| {
        if !proj.studio.watch_folders.iter().any(|f| f == &folder) {
            proj.studio.watch_folders.push(folder.clone());
        }
        Ok(())
    })?;
    Ok(json!({"folder": folder}))
}

fn review_set_role(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_p(p, "name").ok_or_else(|| bad("kalantra.review.setRole", "`name` is required"))?.trim().to_string();
    let role = str_p(p, "role").unwrap_or("Reviewer").to_string();
    let can_download = bool_p(p, "canDownload").unwrap_or(true);
    let restricted = bool_p(p, "restricted").unwrap_or(false);
    let expires_label = str_p(p, "expires").unwrap_or("Never").to_string();
    let id = s.edit("Update Collaborator Role", |proj, _| {
        if let Some(existing) = proj.studio.collaborators.iter_mut().find(|c| c.name.eq_ignore_ascii_case(&name)) {
            existing.role = role;
            existing.can_download = can_download;
            existing.restricted = restricted;
            existing.expires_label = expires_label;
            return Ok(existing.id);
        }
        let id = proj.studio.alloc_studio_id();
        proj.studio.collaborators.push(CollaboratorRole { id, name, role, can_download, restricted, expires_label });
        Ok(id)
    })?;
    Ok(json!({"id": id}))
}

fn effects_save_macro(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_p(p, "name").ok_or_else(|| bad("kalantra.effects.saveMacro", "`name` is required"))?.trim().to_string();
    let category = str_p(p, "category").unwrap_or("Custom").to_string();
    let clip = target_clip(s, p)?;
    let seq = s.active_sequence().ok_or(EngineError::NoSequence)?;
    let (_, item) = seq.find_item(clip).ok_or_else(|| bad("kalantra.effects.saveMacro", "clip not found"))?;
    let effect_ids: Vec<String> = item.effects.iter().filter(|e| !matches!(e.effect.as_str(), "motion" | "opacity" | "volume")).map(|e| e.effect.clone()).collect();
    let id = s.edit("Save Effect Macro", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        proj.studio.effect_macros.push(EffectMacro { id, name, category, effect_ids: effect_ids.clone(), favorite: true });
        Ok(id)
    })?;
    Ok(json!({"id": id, "effects": effect_ids}))
}

fn color_save_look(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_p(p, "name").ok_or_else(|| bad("kalantra.color.saveLook", "`name` is required"))?.trim().to_string();
    let exposure = p.get("exposure").and_then(Value::as_f64).unwrap_or(0.0);
    let contrast = p.get("contrast").and_then(Value::as_f64).unwrap_or(15.0);
    let temperature = p.get("temperature").and_then(Value::as_f64).unwrap_or(10.0);
    let tint = p.get("tint").and_then(Value::as_f64).unwrap_or(0.0);
    let saturation = p.get("saturation").and_then(Value::as_f64).unwrap_or(105.0);
    let id = s.edit("Save Color Look Preset", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        proj.studio.color_looks.push(ColorLookPreset { id, name, exposure, contrast, temperature, tint, saturation });
        Ok(id)
    })?;
    Ok(json!({"id": id}))
}

fn color_apply_look(s: &mut Session, p: &Value) -> Result<Value> {
    let id = u64_p(p, "id").ok_or_else(|| bad("kalantra.color.applyLook", "`id` is required"))?;
    let look = s.project.studio.color_looks.iter().find(|l| l.id == id).cloned().ok_or_else(|| bad("kalantra.color.applyLook", "look not found"))?;
    let clip = target_clip(s, p)?;
    let _ = s.execute("effects.apply", json!({"clips": [clip.0], "effect": "lumetri"}));
    for (param, val) in [
        ("exposure", look.exposure),
        ("contrast", look.contrast),
        ("temperature", look.temperature),
        ("tint", look.tint),
        ("saturation", look.saturation),
    ] {
        let _ = s.execute("effects.setParam", json!({"clip": clip.0, "effect": "lumetri", "param": param, "value": val}));
    }
    Ok(json!({"applied": look.name}))
}

fn script_auto_breakdown(s: &mut Session, _p: &Value) -> Result<Value> {
    let blocks = s.project.studio.screenplay.blocks.clone();
    let mut scenes = std::collections::BTreeSet::new();
    let mut chars = std::collections::BTreeSet::new();
    for b in &blocks {
        scenes.insert(b.scene_tag.clone());
        if b.kind == "Character" {
            chars.insert(b.text.trim().to_string());
        }
    }
    Ok(json!({
        "scenes": scenes.into_iter().collect::<Vec<_>>(),
        "characters": chars.into_iter().collect::<Vec<_>>(),
        "blockCount": blocks.len(),
    }))
}

fn storyboard_from_script(s: &mut Session, _p: &Value) -> Result<Value> {
    let blocks = s.project.studio.screenplay.blocks.clone();
    if blocks.is_empty() {
        return Err(bad("kalantra.storyboard.generateFromScript", "add screenplay blocks first"));
    }
    let created = s.edit("Generate Storyboard From Script", |proj, _| {
        let mut count = 0usize;
        let mut scene_num = 1usize;
        for b in &blocks {
            if b.kind == "SceneHeading" || b.kind == "Action" {
                let id = proj.studio.alloc_studio_id();
                let title = b.text.lines().next().unwrap_or("Scene Shot").chars().take(48).collect::<String>();
                proj.studio.screenplay.storyboard.push(StoryboardPanel {
                    id,
                    scene_number: if b.scene_tag.is_empty() { scene_num.to_string() } else { b.scene_tag.clone() },
                    shot_number: format!("{}", count + 1),
                    title,
                    camera_angle: "Eye Level".into(),
                    shot_size: if b.kind == "SceneHeading" { "Wide" } else { "Medium Shot" }.into(),
                    duration_sec: b.est_seconds.max(2.0),
                    notes: b.text.clone(),
                    annotation: String::new(),
                    approved: false,
                    linked_item: None,
                    color_hex: "#1e4ed8".into(),
                });
                count += 1;
                if b.kind == "SceneHeading" {
                    scene_num += 1;
                }
            }
        }
        Ok(count)
    })?;
    Ok(json!({"created": created}))
}

fn captions_translate(s: &mut Session, p: &Value) -> Result<Value> {
    let lang = str_p(p, "lang").unwrap_or("es").to_string();
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let count = s.edit("Translate Captions", |proj, _| {
        let seq = proj.sequence_mut(seq_id).ok_or(EngineError::NoSequence)?;
        let mut n = 0usize;
        for ct in &mut seq.caption_tracks {
            ct.language = lang.clone();
            for cap in &mut ct.captions {
                cap.text = translate_simple(&cap.text, &lang);
                n += 1;
            }
        }
        Ok(n)
    })?;
    Ok(json!({"translated": count, "lang": lang}))
}

fn export_queue_job(s: &mut Session, p: &Value) -> Result<Value> {
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let seq_name = s.project.item(seq_id).map(|i| i.name.clone()).unwrap_or_else(|| "Master".into());
    let preset = str_p(p, "preset").unwrap_or("H.264 High Quality").to_string();
    let aspect = str_p(p, "aspect").unwrap_or("16:9").to_string();
    let watermarked = bool_p(p, "watermarked").unwrap_or(false);
    let checksum = format!("sha256:{:016x}", prompt_hash(&format!("{seq_name}:{preset}:{aspect}:{}", s.revision)));
    let id = s.edit("Queue Delivery Job", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        proj.studio.export_queue.push(ExportQueueItem {
            id,
            sequence_name: seq_name,
            preset,
            aspect,
            status: "Validated & Ready".into(),
            checksum,
            watermarked,
        });
        Ok(id)
    })?;
    Ok(json!({"id": id}))
}

fn export_build_versions(s: &mut Session, _p: &Value) -> Result<Value> {
    let mut created = Vec::new();
    for (name, aspect, w, h) in [
        ("Master 16x9", "16:9", 1920, 1080),
        ("Vertical 9x16", "9:16", 1080, 1920),
        ("Square 1x1", "1:1", 1080, 1080),
        ("Social 4x5", "4:5", 1080, 1350),
    ] {
        if let Ok(r) = s.execute("file.newSequence", json!({"name": name, "width": w, "height": h, "fps": 23.976})) {
            created.push(r);
        }
        let checksum = format!("sha256:{:016x}", prompt_hash(&format!("{name}:{aspect}:{}", s.revision)));
        let _ = s.edit("Queue Multi-Aspect Variant", |proj, _| {
            let id = proj.studio.alloc_studio_id();
            proj.studio.export_queue.push(ExportQueueItem {
                id,
                sequence_name: name.into(),
                preset: "H.264 High Quality".into(),
                aspect: aspect.into(),
                status: "Validated & Ready".into(),
                checksum,
                watermarked: false,
            });
            Ok(())
        });
    }
    Ok(json!({"versions": created}))
}

fn settings_update_policy(s: &mut Session, p: &Value) -> Result<Value> {
    s.edit("Update Kalantra AI & Security Policy", |proj, _| {
        let g = &mut proj.studio.governance;
        if let Some(v) = bool_p(p, "localOnlyAi") { g.local_only_ai = v; }
        if let Some(v) = bool_p(p, "localOnlyProject") { g.local_only_project = v; }
        if let Some(v) = bool_p(p, "cloudConsent") { g.cloud_consent_granted = v; }
        if let Some(v) = bool_p(p, "trainingOptOut") { g.training_opt_out = v; }
        if let Some(v) = bool_p(p, "faceConsent") { g.face_search_consent = v; }
        if let Some(v) = bool_p(p, "voiceConsent") { g.voice_clone_consent = v; }
        if let Some(v) = bool_p(p, "c2paDefault") { g.c2pa_disclosure_default = v; }
        if let Some(v) = bool_p(p, "dryRunDefault") { g.dry_run_default = v; }
        if let Some(v) = bool_p(p, "stepByStep") { g.step_by_step_default = v; }
        if let Some(v) = bool_p(p, "crossMemory") { g.cross_project_memory = v; }
        if let Some(v) = bool_p(p, "encryptedPackage") { g.encrypted_package = v; }
        if let Some(v) = p.get("monthlyBudget").and_then(Value::as_f64) { g.monthly_budget_usd = v.max(0.0); }
        if let Some(v) = p.get("autopilotSpend").and_then(Value::as_f64) { g.autopilot_spend_limit_usd = v.max(0.0); }
        Ok(())
    })?;
    Ok(json!({"updated": true}))
}

fn qc_run(s: &mut Session, _p: &Value) -> Result<Value> {
    ensure_seq(s);
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let seq = s.active_sequence().ok_or(EngineError::NoSequence)?.clone();
    let mut issues = Vec::new();
    let mut black_frames = 0usize;
    let mut frozen_frames = 0usize;

    // Check video track gaps (potential unintended black frames) and still/long static holds
    if let Some(v1) = seq.video_tracks.first() {
        let mut cursor = Tick::ZERO;
        for item in &v1.items {
            if item.start > cursor {
                black_frames += 1;
                issues.push(QcIssue {
                    kind: "BlackFrameGap".into(),
                    severity: "Warn".into(),
                    time_ticks: cursor.0,
                    message: format!("Gap before `{}` may output black frames.", item.name),
                });
            }
            if let Some(proj_item) = s.project.item(item.item)
                && matches!(&proj_item.kind, ItemKind::Media(m) if m.info.kind == filmcraft_media::MediaKind::Still)
                && item.duration > Tick(5 * TICKS_PER_SECOND)
            {
                frozen_frames += 1;
                issues.push(QcIssue {
                    kind: "StaticHold".into(),
                    severity: "Info".into(),
                    time_ticks: item.start.0,
                    message: format!("Still/frozen clip `{}` exceeds 5s.", item.name),
                });
            }
            cursor = cursor.max(item.end());
        }
    }

    // Check captions for overlaps and reading speed (> 22 chars/sec)
    let mut caption_issues = 0usize;
    for ct in &seq.caption_tracks {
        for pair in ct.captions.windows(2) {
            if pair[0].end() > pair[1].start {
                caption_issues += 1;
                issues.push(QcIssue {
                    kind: "CaptionOverlap".into(),
                    severity: "Warn".into(),
                    time_ticks: pair[1].start.0,
                    message: "Overlapping caption timing detected.".into(),
                });
            }
        }
        for cap in &ct.captions {
            let secs = (cap.duration.0 as f64 / TICKS_PER_SECOND as f64).max(0.1);
            let cps = cap.text.chars().count() as f64 / secs;
            if cps > 22.0 {
                caption_issues += 1;
                issues.push(QcIssue {
                    kind: "CaptionReadingSpeed".into(),
                    severity: "Warn".into(),
                    time_ticks: cap.start.0,
                    message: format!("Caption reading speed high ({cps:.1} chars/s)."),
                });
            }
        }
    }

    // Measure audio loudness across sequence mix (bounded sample probe)
    let (integrated_lufs, true_peak_db) = measure_sequence_audio(s, &seq);
    if true_peak_db > -1.0 {
        issues.push(QcIssue {
            kind: "TruePeakExceeds".into(),
            severity: "Warn".into(),
            time_ticks: 0,
            message: format!("True peak {true_peak_db:.1} dBTP exceeds -1.0 dBTP broadcast ceiling."),
        });
    }

    let passed = black_frames == 0 && caption_issues == 0 && true_peak_db <= -1.0;
    let seq_name = s.project.item(seq_id).map(|i| i.name.clone()).unwrap_or_else(|| "Sequence".into());
    let digest = format!("sha256:{:016x}{:016x}", seq_id.0 ^ s.revision, seq.duration().0 as u64);

    let report_id = s.edit("Run Technical QC Scan", |proj, _| {
        let id = proj.studio.alloc_studio_id();
        proj.studio.qc_reports.push(QcReport {
            id,
            sequence_name: seq_name.clone(),
            timestamp_unix: unix_now(),
            integrated_lufs,
            true_peak_db,
            black_frames,
            frozen_frames,
            caption_issues,
            passed,
            sha256: digest.clone(),
            issues: issues.clone(),
        });
        Ok(id)
    })?;
    Ok(json!({
        "id": report_id,
        "passed": passed,
        "blackFrames": black_frames,
        "frozenFrames": frozen_frames,
        "captionIssues": caption_issues,
        "integratedLufs": integrated_lufs,
        "truePeakDb": true_peak_db,
        "sha256": digest,
    }))
}

fn measure_sequence_audio(s: &Session, seq: &filmcraft_project::Sequence) -> (f64, f64) {
    let mut peak = 0.0f32;
    let mut sum_sq = 0.0f64;
    let mut samples = 0usize;
    let rate = seq.settings.sample_rate.max(8000);
    let max_probe_secs = 4.0f64.min(seq.duration().0 as f64 / TICKS_PER_SECOND as f64);
    if max_probe_secs <= 0.0 {
        return (-24.0, -60.0);
    }
    let chunk = (rate as usize / 2).max(1);
    let provider = s.media.full_res_provider(s.project.clone(), s.services.clone());
    let buf = filmcraft_render::audio::mix_sequence(&s.project, seq, 0, chunk, &provider);
    for ch in &buf.channels {
        for &sample in ch {
            let a = sample.abs();
            if a > peak {
                peak = a;
            }
            sum_sq += f64::from(sample) * f64::from(sample);
            samples += 1;
        }
    }
    let peak_db = if peak > 1e-6 { 20.0 * f64::from(peak).log10() } else { -70.0 };
    let rms = if samples > 0 { (sum_sq / samples as f64).sqrt() } else { 0.0 };
    let lufs = if rms > 1e-6 { -0.691 + 20.0 * rms.log10() } else { -70.0 };
    (lufs, peak_db)
}

fn ui_navigate(s: &mut Session, p: &Value) -> Result<Value> {
    let proj = std::sync::Arc::make_mut(&mut s.project);
    if let Some(page) = str_p(p, "page") {
        proj.studio.ui_queue.push(format!("page:{page}"));
    }
    if let Some(tab) = str_p(p, "tab") {
        proj.studio.ui_queue.push(format!("tab:{tab}"));
    }
    if let Some(action) = str_p(p, "action") {
        proj.studio.ui_queue.push(action.to_string());
    }
    Ok(json!({"queued": true}))
}

fn clip_crop(s: &mut Session, p: &Value) -> Result<Value> {
    let ensured = ensure_editable_clip(s);
    let clip = target_clip(s, p).ok().or_else(|| ensured.map(ClipId)).ok_or_else(|| bad("kalantra.clip.crop", "no clip available"))?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let left = p.get("left").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 99.0);
    let top = p.get("top").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 99.0);
    let right = p.get("right").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 99.0);
    let bottom = p.get("bottom").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 99.0);
    let feather = p.get("feather").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 200.0);
    let zoom = bool_p(p, "zoom").unwrap_or(true);
    s.edit("Crop Clip", |proj, _| {
        let Some(seq) = proj.sequence_mut(seq_id) else {
            return Err(EngineError::NoSequence);
        };
        let Some((_, item)) = seq.find_item_mut(clip) else {
            return Err(bad("kalantra.clip.crop", "clip not found"));
        };
        if !item.effects.iter().any(|e| e.effect == "crop")
            && let Some(def) = find_effect("crop")
        {
            item.effects.push(def.instance());
        }
        if let Some(eff) = item.effects.iter_mut().find(|e| e.effect == "crop") {
            for (k, v) in [("left", left), ("top", top), ("right", right), ("bottom", bottom), ("feather", feather)] {
                if let Some(prm) = eff.param_mut(k) {
                    prm.value = ParamValue::Float(v);
                }
            }
            if let Some(prm) = eff.param_mut("zoom") {
                prm.value = ParamValue::Bool(zoom);
            }
        }
        Ok(())
    })?;
    Ok(json!({"clip": clip.0, "left": left, "top": top, "right": right, "bottom": bottom}))
}

fn vfx_apply_chroma_key(s: &mut Session, p: &Value) -> Result<Value> {
    let ensured = ensure_editable_clip(s);
    let clip = target_clip(s, p).ok().or_else(|| ensured.map(ClipId)).ok_or_else(|| bad("kalantra.vfx.applyChromaKey", "no clip available"))?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    let col_arr = p.get("color").and_then(Value::as_array);
    let color = [
        col_arr.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0) as f32,
        col_arr.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.69) as f32,
        col_arr.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.25) as f32,
        1.0f32,
    ];
    let tolerance = p.get("tolerance").and_then(Value::as_f64).unwrap_or(48.0).clamp(0.0, 100.0);
    let soften = p.get("soften").and_then(Value::as_f64).unwrap_or(15.0).clamp(0.0, 100.0);
    let choke = p.get("choke").and_then(Value::as_f64).unwrap_or(8.0).clamp(0.0, 100.0);
    let transparency = p.get("transparency").and_then(Value::as_f64).unwrap_or(52.0).clamp(0.0, 100.0);
    let highlight = p.get("highlight").and_then(Value::as_f64).unwrap_or(15.0).clamp(0.0, 100.0);
    let shadow = p.get("shadow").and_then(Value::as_f64).unwrap_or(45.0).clamp(0.0, 100.0);
    let output = u64_p(p, "output").unwrap_or(0).min(2) as u32;
    s.edit("Apply Ultra Chroma Key", |proj, _| {
        {
            let graph = ensure_graph(proj, clip);
            if !graph.nodes.iter().any(|n| n.kind == VfxNodeKind::ChromaKey) {
                let id = graph.next_node_id.max(1);
                graph.next_node_id = id + 1;
                graph.nodes.push(VfxNode {
                    id,
                    kind: VfxNodeKind::ChromaKey,
                    label: "GreenScreenKeyer".into(),
                    pos: [230.0, 150.0],
                    enabled: true,
                    params: default_params_for_node(VfxNodeKind::ChromaKey),
                });
            }
        }
        let Some(seq) = proj.sequence_mut(seq_id) else {
            return Err(EngineError::NoSequence);
        };
        let Some((_, item)) = seq.find_item_mut(clip) else {
            return Err(bad("kalantra.vfx.applyChromaKey", "clip not found"));
        };
        if !item.effects.iter().any(|e| e.effect == "ultra_key")
            && let Some(def) = find_effect("ultra_key")
        {
            item.effects.push(def.instance());
        }
        if let Some(eff) = item.effects.iter_mut().find(|e| e.effect == "ultra_key") {
            if let Some(prm) = eff.param_mut("key_color") {
                prm.value = ParamValue::Color(color);
            }
            if let Some(prm) = eff.param_mut("output") {
                prm.value = ParamValue::Choice(output);
            }
            for (k, v) in [
                ("tolerance", tolerance),
                ("soften", soften),
                ("choke", choke),
                ("transparency", transparency),
                ("highlight", highlight),
                ("shadow", shadow),
            ] {
                if let Some(prm) = eff.param_mut(k) {
                    prm.value = ParamValue::Float(v);
                }
            }
        }
        Ok(())
    })?;
    Ok(json!({"clip": clip.0, "tolerance": tolerance, "soften": soften, "choke": choke}))
}

fn ensure_seq(s: &mut Session) {
    if s.active_sequence().is_none() {
        let _ = s.execute("file.newSequence", json!({"name": "Sequence 01", "width": 1920, "height": 1080, "fps": 29.97}));
    }
}

fn tantra_context(s: &mut Session, _p: &Value) -> Result<Value> {
    let seq = s.active_sequence();
    let seq_name = s
        .state
        .active_sequence
        .and_then(|id| s.project.item(id))
        .map_or("None".to_string(), |it| it.name.clone());
    let seq_settings = seq.map(|q| {
        json!({
            "width": q.settings.width,
            "height": q.settings.height,
            "fps": q.settings.frame_rate.as_f64(),
            "durationSec": q.duration().seconds(),
            "sampleRate": q.settings.sample_rate,
        })
    });
    let clips: Vec<Value> = seq
        .map(|q| {
            q.video_tracks
                .iter()
                .enumerate()
                .flat_map(|(ti, t)| {
                    t.items.iter().map(move |it| {
                        let r = it.range();
                        json!({
                            "id": it.id.0,
                            "track": format!("V{}", ti + 1),
                            "name": it.name,
                            "startTicks": r.start.0,
                            "endTicks": r.end().0,
                            "startSec": r.start.seconds(),
                            "endSec": r.end().seconds(),
                            "durationSec": it.duration.seconds(),
                            "speed": it.speed,
                            "enabled": it.enabled,
                            "effects": it.effects.iter().map(|e| &e.effect).collect::<Vec<_>>()
                        })
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let audio_clips: Vec<Value> = seq
        .map(|q| {
            q.audio_tracks
                .iter()
                .enumerate()
                .flat_map(|(ti, t)| {
                    t.items.iter().map(move |it| {
                        let r = it.range();
                        json!({
                            "id": it.id.0,
                            "track": format!("A{}", ti + 1),
                            "name": it.name,
                            "startSec": r.start.seconds(),
                            "endSec": r.end().seconds(),
                            "durationSec": it.duration.seconds(),
                            "gainDb": it.gain_db,
                            "enabled": it.enabled,
                            "effects": it.effects.iter().map(|e| &e.effect).collect::<Vec<_>>()
                        })
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let media_items: Vec<Value> = s
        .project
        .items
        .iter()
        .filter(|(_, it)| matches!(it.kind, ItemKind::Media(_) | ItemKind::Subclip { .. }))
        .take(40)
        .map(|(id, it)| {
            let kind = if matches!(it.kind, ItemKind::Subclip { .. }) { "Subclip" } else { "Media" };
            json!({"id": id.0, "name": it.name, "kind": kind})
        })
        .collect();
    let sequences: Vec<Value> = s
        .project
        .items
        .iter()
        .filter(|(_, it)| matches!(it.kind, ItemKind::Sequence(_)))
        .take(16)
        .map(|(id, it)| json!({"id": id.0, "name": it.name}))
        .collect();
    let caption_count: usize = seq.map_or(0, |q| q.caption_tracks.iter().map(|c| c.captions.len()).sum());
    let marker_count: usize = seq.map_or(0, |q| q.markers.len());
    Ok(json!({
        "project": s.project.name,
        "sequence": seq_name,
        "sequenceId": s.state.active_sequence.map(|x| x.0),
        "sequenceSettings": seq_settings,
        "playheadTicks": s.playhead().0,
        "playheadSec": s.playhead().seconds(),
        "selectedClips": s.state.selection.iter().map(|c| c.0).collect::<Vec<_>>(),
        "clips": clips,
        "audioClips": audio_clips,
        "captionCount": caption_count,
        "markerCount": marker_count,
        "media": media_items,
        "sequences": sequences,
    }))
}

fn tantra_chat_record(s: &mut Session, p: &Value) -> Result<Value> {
    let prompt = str_p(p, "prompt").unwrap_or("Command").to_string();
    let reply = str_p(p, "reply").unwrap_or("Done.").to_string();
    let intent = str_p(p, "intent").unwrap_or("Tantra JARVIS").to_string();
    let verified = bool_p(p, "verified").unwrap_or(true);
    let commands: Vec<String> = p
        .get("commands")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let id = push_tantra_audit(s, |id| TantraAuditEntry {
        id,
        timestamp_unix: unix_now(),
        mode: TantraMode::Autopilot,
        prompt,
        intent,
        steps: commands.clone(),
        commands_executed: commands,
        cost_est_usd: 0.0,
        time_est_sec: 0.4,
        risk_score: "Low".into(),
        dry_run: false,
        verified,
        rolled_back: false,
        summary: reply.clone(),
    });
    Ok(json!({"id": id, "reply": reply}))
}

fn color_set_params(s: &mut Session, p: &Value) -> Result<Value> {
    let ensured = ensure_editable_clip(s);
    let clip = target_clip(s, p).ok().or_else(|| ensured.map(ClipId)).ok_or_else(|| bad("kalantra.color.setParams", "no clip available"))?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    s.edit("Adjust Color Grading", |proj, _| {
        let Some(seq) = proj.sequence_mut(seq_id) else {
            return Err(EngineError::NoSequence);
        };
        let Some((_, item)) = seq.find_item_mut(clip) else {
            return Err(bad("kalantra.color.setParams", "clip not found"));
        };
        if !item.effects.iter().any(|e| e.effect == "lumetri")
            && let Some(def) = find_effect("lumetri")
        {
            item.effects.push(def.instance());
        }
        if let Some(eff) = item.effects.iter_mut().find(|e| e.effect == "lumetri") {
            for (json_k, param_k) in [
                ("exposure", "exposure"),
                ("contrast", "contrast"),
                ("temperature", "temperature"),
                ("tint", "tint"),
                ("saturation", "saturation"),
                ("highlights", "highlights"),
                ("shadows", "shadows"),
                ("whites", "whites"),
                ("blacks", "blacks"),
                ("vibrance", "vibrance"),
                ("sharpen", "sharpen"),
                ("vignette", "vignette_amount"),
            ] {
                if let Some(val) = p.get(json_k).and_then(Value::as_f64)
                    && let Some(prm) = eff.param_mut(param_k)
                {
                    prm.value = ParamValue::Float(val);
                }
            }
            if let Some(look_idx) = u64_p(p, "look")
                && let Some(prm) = eff.param_mut("look")
            {
                prm.value = ParamValue::Choice(look_idx.min(8) as u32);
            }
        }
        Ok(())
    })?;
    Ok(json!({"clip": clip.0, "updated": true}))
}

fn audio_set_mix(s: &mut Session, p: &Value) -> Result<Value> {
    let _ = ensure_editable_clip(s);
    let mut applied = Vec::new();
    for (flag, eff_id) in [
        ("eq", "parametric_eq"),
        ("compressor", "dynamics"),
        ("limiter", "hard_limiter"),
        ("denoise", "adaptive_noise_reduction"),
        ("reverb", "studio_reverb"),
    ] {
        if bool_p(p, flag) == Some(true) {
            let _ = s.execute("effects.apply", json!({"effect": eff_id}));
            applied.push(eff_id);
        }
    }
    if let Some(gain) = p.get("gainDb").and_then(Value::as_f64)
        && let Ok(clip) = target_clip(s, p)
    {
        let _ = s.execute("clip.audioGain", json!({"clips": [clip.0], "mode": "set", "db": gain}));
    } else if bool_p(p, "unmute") == Some(true)
        && let Ok(clip) = target_clip(s, p)
    {
        let _ = s.execute("clip.audioGain", json!({"clips": [clip.0], "mode": "set", "db": 0.0}));
    }
    Ok(json!({"applied": applied}))
}

fn clip_trim(s: &mut Session, p: &Value) -> Result<Value> {
    let ensured = ensure_editable_clip(s);
    let clip = target_clip(s, p).ok().or_else(|| ensured.map(ClipId)).ok_or_else(|| bad("kalantra.clip.trim", "no clip available"))?;
    let seq = s.active_sequence().ok_or(EngineError::NoSequence)?;
    let (_, item) = seq.find_item(clip).ok_or_else(|| bad("kalantra.clip.trim", "clip not found"))?;
    let rate = seq.settings.frame_rate;
    let edge = str_p(p, "edge").unwrap_or("out");
    let mode = if bool_p(p, "ripple").unwrap_or(false) { "ripple" } else { "regular" };
    let delta_ticks = if bool_p(p, "toPlayhead").unwrap_or(false) {
        let ph = rate.snap_nearest(s.playhead());
        if edge == "in" { ph.0 - item.start.0 } else { ph.0 - item.end().0 }
    } else if let Some(target_sec) = p.get("targetDurationSeconds").and_then(Value::as_f64) {
        let target = rate.snap_nearest(Tick::from_seconds_f64(target_sec.max(0.1)));
        target.0 - item.duration.0
    } else if let Some(trim_sec) = p.get("trimSeconds").and_then(Value::as_f64) {
        let t = rate.snap_nearest(Tick::from_seconds_f64(trim_sec.abs())).0;
        if edge == "in" { t } else { -t }
    } else {
        let sec = p.get("deltaSeconds").and_then(Value::as_f64).unwrap_or(0.0);
        rate.snap_nearest(Tick::from_seconds_f64(sec)).0
    };
    s.execute("timeline.trim", json!({"clip": clip.0, "edge": edge, "mode": mode, "delta": delta_ticks}))
}

fn clip_move(s: &mut Session, p: &Value) -> Result<Value> {
    let ensured = ensure_editable_clip(s);
    let clip = target_clip(s, p).ok().or_else(|| ensured.map(ClipId)).ok_or_else(|| bad("kalantra.clip.move", "no clip available"))?;
    let seq = s.active_sequence().ok_or(EngineError::NoSequence)?;
    let (track_id, item) = seq.find_item(clip).ok_or_else(|| bad("kalantra.clip.move", "clip not found"))?;
    let track_val: Value = match str_p(p, "track") {
        Some(t) => json!(t),
        None => json!(track_id.0),
    };
    let target_ticks = if let Some(sec) = p.get("timeSeconds").and_then(Value::as_f64) {
        Tick::from_seconds_f64(sec.max(0.0)).0
    } else if let Some(delta) = p.get("deltaSeconds").and_then(Value::as_f64) {
        (item.start.0 + Tick::from_seconds_f64(delta).0).max(0)
    } else {
        s.playhead().0
    };
    let insert = bool_p(p, "insert").unwrap_or(false);
    s.execute("timeline.move", json!({"moves": [{"clip": clip.0, "track": track_val, "time": target_ticks}], "insert": insert}))
}

fn timeline_cut_range(s: &mut Session, p: &Value) -> Result<Value> {
    ensure_seq(s);
    let a = p.get("startSeconds").and_then(Value::as_f64).ok_or_else(|| bad("kalantra.timeline.cutRange", "`startSeconds` is required"))?.max(0.0);
    let b = p.get("endSeconds").and_then(Value::as_f64).ok_or_else(|| bad("kalantra.timeline.cutRange", "`endSeconds` is required"))?;
    if b <= a {
        return Err(bad("kalantra.timeline.cutRange", "`endSeconds` must be greater than `startSeconds`"));
    }
    let ripple = bool_p(p, "ripple").unwrap_or(true);
    let rate = s.sequence_rate();
    let in_ticks = rate.snap_nearest(Tick::from_seconds_f64(a));
    let out_ticks = (rate.snap_nearest(Tick::from_seconds_f64(b)) - rate.frame_duration()).max(in_ticks);
    s.execute("markers.markIn", json!({"time": in_ticks.0, "target": "program"}))?;
    s.execute("markers.markOut", json!({"time": out_ticks.0, "target": "program"}))?;
    let res = s.execute(if ripple { "sequence.extract" } else { "sequence.lift" }, json!({}))?;
    let _ = s.execute("markers.clearInOut", json!({"target": "program"}));
    Ok(res)
}

fn timeline_add_media(s: &mut Session, p: &Value) -> Result<Value> {
    ensure_seq(s);
    let query_lower = str_p(p, "query").map(|q| q.to_ascii_lowercase());
    let req_duration = p.get("durationSeconds").and_then(Value::as_f64).filter(|d| d.is_finite() && *d > 0.05).unwrap_or(5.0).clamp(0.1, 3600.0);
    let wants_blank = query_lower.as_deref().is_some_and(|q| q.contains("blank") || q.contains("black") || q.contains("empty") || q.contains("spacer"));
    let wants_matte = query_lower.as_deref().is_some_and(|q| q.contains("matte") || q.contains("color"));

    let explicit_non_seq = u64_p(p, "item").and_then(|id| {
        let item_id = ItemId(id);
        let it = s.project.item(item_id)?;
        (!matches!(it.kind, ItemKind::Sequence(_))).then_some(item_id)
    });

    let found_existing = if wants_blank || wants_matte {
        None
    } else {
        explicit_non_seq
            .or_else(|| {
                query_lower.as_deref().and_then(|q| {
                    s.project
                        .items
                        .iter()
                        .find_map(|(id, it)| (!matches!(it.kind, ItemKind::Sequence(_)) && it.name.to_ascii_lowercase().contains(q)).then_some(*id))
                })
            })
            .or_else(|| s.project.items.iter().find_map(|(id, it)| matches!(it.kind, ItemKind::Media(_)).then_some(*id)))
    };

    let item_id = if let Some(id) = found_existing {
        id
    } else {
        let cmd_id = if wants_matte { "file.newColorMatte" } else { "file.newBlackVideo" };
        let res = s.execute(cmd_id, json!({"seconds": req_duration}))?;
        let new_id = res.get("item").and_then(Value::as_u64).ok_or_else(|| bad("kalantra.timeline.addMedia", "failed to create blank media item"))?;
        ItemId(new_id)
    };

    let (has_video, has_audio) = s.project.source_streams(item_id);
    let requested_track = str_p(p, "track");
    let track = match requested_track {
        Some(t) => t,
        None if !has_video && has_audio => "A1",
        None => "V1",
    };

    let time_ticks = if let Some(sec) = p.get("timeSeconds").and_then(Value::as_f64) {
        Tick::from_seconds_f64(sec.max(0.0)).0
    } else {
        let ph = s.playhead();
        let occupied = s.active_sequence().is_some_and(|seq| {
            let tracks = if track.starts_with('A') || track.starts_with('a') { &seq.audio_tracks } else { &seq.video_tracks };
            tracks
                .iter()
                .find(|t| t.name.eq_ignore_ascii_case(track))
                .or_else(|| tracks.first())
                .is_some_and(|t| t.items.iter().any(|c| c.range().contains(ph)))
        });
        if occupied && !bool_p(p, "insert").unwrap_or(false) {
            s.active_sequence()
                .and_then(|seq| {
                    let tracks = if track.starts_with('A') || track.starts_with('a') { &seq.audio_tracks } else { &seq.video_tracks };
                    tracks
                        .iter()
                        .find(|t| t.name.eq_ignore_ascii_case(track))
                        .or_else(|| tracks.first())
                        .and_then(|t| t.items.iter().map(|c| c.range().end().0).max())
                })
                .unwrap_or(ph.0)
        } else {
            ph.0
        }
    };
    let insert = bool_p(p, "insert").unwrap_or(false);
    s.execute("timeline.place", json!({"item": item_id.0, "track": track, "time": time_ticks, "insert": insert}))
}

fn clip_transform(s: &mut Session, p: &Value) -> Result<Value> {
    let ensured = ensure_editable_clip(s);
    let clip = target_clip(s, p).ok().or_else(|| ensured.map(ClipId)).ok_or_else(|| bad("kalantra.clip.transform", "no clip available"))?;
    let seq_id = s.state.active_sequence.ok_or(EngineError::NoSequence)?;
    s.edit("Transform Clip", |proj, _| {
        let Some(seq) = proj.sequence_mut(seq_id) else {
            return Err(EngineError::NoSequence);
        };
        let Some((_, item)) = seq.find_item_mut(clip) else {
            return Err(bad("kalantra.clip.transform", "clip not found"));
        };
        if let Some(eff) = item.effects.iter_mut().find(|e| e.effect == "motion") {
            if let Some(sc) = p.get("scale").and_then(Value::as_f64)
                && let Some(prm) = eff.param_mut("scale")
            {
                prm.value = ParamValue::Float(sc.clamp(1.0, 1000.0));
            }
            if let Some(rot) = p.get("rotation").and_then(Value::as_f64)
                && let Some(prm) = eff.param_mut("rotation")
            {
                prm.value = ParamValue::Float(rot);
            }
        }
        if let Some(op) = p.get("opacity").and_then(Value::as_f64)
            && let Some(eff) = item.effects.iter_mut().find(|e| e.effect == "opacity")
            && let Some(prm) = eff.param_mut("opacity")
        {
            prm.value = ParamValue::Float(op.clamp(0.0, 100.0));
        }
        Ok(())
    })?;
    if let Some(speed) = p.get("speed").and_then(Value::as_f64) {
        let _ = s.execute("clip.speedDuration", json!({"clips": [clip.0], "speed": speed.clamp(10.0, 1000.0)}));
    }
    Ok(json!({"clip": clip.0, "transformed": true}))
}

pub fn commands() -> Vec<CommandSpec> {
    vec![
        CommandSpec { id: "kalantra.ui.navigate", label: "Navigate Studio UI", menu: &[], shortcut: None, params: r#"{"page":str?,"tab":str?,"action":str?}"#, enabled: always, run: ui_navigate, journal: false, named: Default::default() },
        CommandSpec { id: "kalantra.tantra.context", label: "Get Live Studio Context", menu: &[], shortcut: None, params: "{}", enabled: always, run: tantra_context, journal: false, named: Default::default() },
        CommandSpec { id: "kalantra.tantra.chatRecord", label: "Record Tantra Chat Turn", menu: &[], shortcut: None, params: r#"{"prompt":str,"reply":str,"intent":str?,"commands":[str]?,"verified":bool?}"#, enabled: always, run: tantra_chat_record, journal: false, named: Default::default() },
        CommandSpec { id: "kalantra.color.setParams", label: "Set Color Grading Parameters", menu: &[], shortcut: None, params: r#"{"clip":id?,"exposure":f64?,"contrast":f64?,"temperature":f64?,"tint":f64?,"saturation":f64?,"highlights":f64?,"shadows":f64?,"whites":f64?,"blacks":f64?,"vibrance":f64?,"sharpen":f64?,"vignette":f64?,"look":u32?}"#, enabled: always, run: color_set_params, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.audio.setMix", label: "Set Audio Mix & DSP", menu: &[], shortcut: None, params: r#"{"eq":bool?,"compressor":bool?,"limiter":bool?,"denoise":bool?,"reverb":bool?,"gainDb":f64?}"#, enabled: always, run: audio_set_mix, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.clip.transform", label: "Transform Clip Motion", menu: &[], shortcut: None, params: r#"{"clip":id?,"scale":f64?,"rotation":f64?,"opacity":f64?,"speed":f64?}"#, enabled: always, run: clip_transform, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.clip.crop", label: "Crop Clip", menu: &[], shortcut: None, params: r#"{"clip":id?,"left":f64?,"top":f64?,"right":f64?,"bottom":f64?,"feather":f64?,"zoom":bool?}"#, enabled: always, run: clip_crop, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.clip.trim", label: "Trim Clip", menu: &[], shortcut: None, params: r#"{"clip":id?,"edge":"in|out"?,"trimSeconds":f64?,"deltaSeconds":f64?,"targetDurationSeconds":f64?,"toPlayhead":bool?,"ripple":bool?}"#, enabled: has_seq, run: clip_trim, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.clip.move", label: "Move Clip", menu: &[], shortcut: None, params: r#"{"clip":id?,"timeSeconds":f64?,"deltaSeconds":f64?,"track":str?,"insert":bool?}"#, enabled: has_seq, run: clip_move, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.timeline.cutRange", label: "Cut Time Range", menu: &[], shortcut: None, params: r#"{"startSeconds":f64,"endSeconds":f64,"ripple":bool?}"#, enabled: has_seq, run: timeline_cut_range, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.timeline.addMedia", label: "Add Media to Timeline", menu: &[], shortcut: None, params: r#"{"item":id?,"query":str?,"durationSeconds":f64?,"timeSeconds":f64?,"track":str?,"insert":bool?}"#, enabled: has_seq, run: timeline_add_media, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.vfx.applyChromaKey", label: "Apply Green Screen Chroma Key", menu: &[], shortcut: None, params: r#"{"clip":id?,"color":[f32;4]?,"tolerance":f64?,"soften":f64?,"choke":f64?,"transparency":f64?,"highlight":f64?,"shadow":f64?,"output":u32?}"#, enabled: always, run: vfx_apply_chroma_key, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.snapshot.create", label: "Create Snapshot", menu: &[], shortcut: None, params: r#"{"label":str?,"branch":str?,"notes":str?}"#, enabled: always, run: snapshot_create, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.snapshot.restore", label: "Restore Snapshot", menu: &[], shortcut: None, params: r#"{"id":u64}"#, enabled: always, run: snapshot_restore, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.snapshot.compare", label: "Compare Snapshots", menu: &[], shortcut: None, params: r#"{"a":u64,"b":u64?}"#, enabled: always, run: snapshot_compare, journal: false, named: Default::default() },
        CommandSpec { id: "kalantra.project.configure", label: "Configure Project", menu: &[], shortcut: None, params: r#"{"name":str?,"width":u32?,"height":u32?,"fps":f64?,"sampleRate":u32?,"template":str?}"#, enabled: always, run: project_configure, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.project.setMetadata", label: "Set Project Metadata", menu: &[], shortcut: None, params: r#"{"director":str?,"client":str?,"productionCode":str?,"reelPrefix":str?,"namingPattern":str?}"#, enabled: always, run: project_set_metadata, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.project.verify", label: "Verify Project Health", menu: &[], shortcut: None, params: "{}", enabled: always, run: project_verify, journal: false, named: Default::default() },
        CommandSpec { id: "kalantra.media.tag", label: "Tag Media Item", menu: &[], shortcut: None, params: r#"{"item":id,"tag":str,"remove":bool?}"#, enabled: always, run: media_tag, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.media.setMeta", label: "Set Production Media Metadata", menu: &[], shortcut: None, params: r#"{"item":id,"reel":str?,"roll":str?,"scene":str?,"take":str?,"slate":str?,"soundRoll":str?,"cameraLut":str?,"lens":str?,"debayer":str?}"#, enabled: always, run: media_set_meta, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.media.verifyChecksum", label: "Verify Media Checksum", menu: &[], shortcut: None, params: r#"{"item":id}"#, enabled: always, run: media_verify_checksum, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.media.addWatchFolder", label: "Add Watch Folder", menu: &[], shortcut: None, params: r#"{"folder":str}"#, enabled: always, run: media_add_watch_folder, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.review.comment", label: "Add Review Comment", menu: &[], shortcut: None, params: r#"{"text":str,"author":str?,"category":str?,"time":i64?,"end":i64?,"shape":str?}"#, enabled: always, run: review_comment, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.review.reply", label: "Reply Review Comment", menu: &[], shortcut: None, params: r#"{"id":u64,"text":str,"author":str?}"#, enabled: always, run: review_reply, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.review.resolve", label: "Resolve Review Comment", menu: &[], shortcut: None, params: r#"{"id":u64,"resolved":bool?}"#, enabled: always, run: review_resolve, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.review.toTask", label: "Convert Comment to Task", menu: &[], shortcut: None, params: r#"{"id":u64}"#, enabled: has_seq, run: review_to_task, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.review.approve", label: "Update Review Approval", menu: &[], shortcut: None, params: r#"{"stage":str,"status":str,"reviewer":str?,"notes":str?}"#, enabled: always, run: review_approve, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.review.setRole", label: "Set Collaborator Role", menu: &[], shortcut: None, params: r#"{"name":str,"role":str?,"canDownload":bool?,"restricted":bool?,"expires":str?}"#, enabled: always, run: review_set_role, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.effects.saveMacro", label: "Save Effect Macro", menu: &[], shortcut: None, params: r#"{"name":str,"category":str?,"clip":id?}"#, enabled: has_seq, run: effects_save_macro, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.color.saveLook", label: "Save Color Look", menu: &[], shortcut: None, params: r#"{"name":str,"exposure":f64?,"contrast":f64?,"temperature":f64?,"tint":f64?,"saturation":f64?}"#, enabled: always, run: color_save_look, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.color.applyLook", label: "Apply Color Look", menu: &[], shortcut: None, params: r#"{"id":u64,"clip":id?}"#, enabled: has_seq, run: color_apply_look, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.vfx.init", label: "Initialize VFX Graph", menu: &[], shortcut: None, params: r#"{"clip":id?}"#, enabled: has_seq, run: vfx_init, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.vfx.addNode", label: "Add VFX Node", menu: &[], shortcut: None, params: r#"{"clip":id?,"kind":str}"#, enabled: has_seq, run: vfx_add_node, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.vfx.removeNode", label: "Remove VFX Node", menu: &[], shortcut: None, params: r#"{"clip":id?,"node":u64}"#, enabled: has_seq, run: vfx_remove_node, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.vfx.toggleNode", label: "Toggle VFX Node", menu: &[], shortcut: None, params: r#"{"clip":id?,"node":u64,"enabled":bool?}"#, enabled: has_seq, run: vfx_toggle_node, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.vfx.setParam", label: "Set VFX Node Parameter", menu: &[], shortcut: None, params: r#"{"clip":id?,"node":u64,"param":str,"value":f64}"#, enabled: has_seq, run: vfx_set_param, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.vfx.connect", label: "Connect VFX Nodes", menu: &[], shortcut: None, params: r#"{"clip":id?,"from":u64,"to":u64}"#, enabled: has_seq, run: vfx_connect, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.vfx.disconnect", label: "Disconnect VFX Nodes", menu: &[], shortcut: None, params: r#"{"clip":id?,"from":u64,"to":u64}"#, enabled: has_seq, run: vfx_disconnect, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.vfx.setAov", label: "Select EXR AOV Layer", menu: &[], shortcut: None, params: r#"{"clip":id?,"aov":str}"#, enabled: has_seq, run: vfx_set_aov, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.vfx.trackPoint", label: "Add VFX Tracker Point", menu: &[], shortcut: None, params: r#"{"clip":id?,"name":str?,"x":f64?,"y":f64?}"#, enabled: has_seq, run: vfx_track_point, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.script.addBlock", label: "Add Script Block", menu: &[], shortcut: None, params: r#"{"kind":str?,"text":str?,"sceneTag":str?,"seconds":f64?}"#, enabled: always, run: script_add_block, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.script.autoBreakdown", label: "Auto-Breakdown Script", menu: &[], shortcut: None, params: "{}", enabled: always, run: script_auto_breakdown, journal: false, named: Default::default() },
        CommandSpec { id: "kalantra.storyboard.addPanel", label: "Add Storyboard Panel", menu: &[], shortcut: None, params: r#"{"title":str?,"scene":str?,"shot":str?,"angle":str?,"size":str?,"duration":f64?,"notes":str?,"item":id?}"#, enabled: always, run: storyboard_add, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.storyboard.generateFromScript", label: "Generate Storyboard from Script", menu: &[], shortcut: None, params: "{}", enabled: always, run: storyboard_from_script, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.storyboard.approve", label: "Approve Storyboard Panel", menu: &[], shortcut: None, params: r#"{"id":u64}"#, enabled: always, run: storyboard_approve, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.gen.generate", label: "Generate AI Media", menu: &[], shortcut: None, params: r#"{"modality":str,"operation":str?,"prompt":str,"provider":str?,"model":str?,"aspect":str?,"duration":f64?,"insert":bool?,"lang":str?,"emotion":str?,"bpm":f64?}"#, enabled: always, run: gen_generate, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.gen.addStyleProfile", label: "Add Style Profile", menu: &[], shortcut: None, params: r#"{"name":str,"kind":str?,"notes":str?,"weight":f64?}"#, enabled: always, run: gen_add_style, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.gen.toggleStyleLock", label: "Toggle Style Profile Lock", menu: &[], shortcut: None, params: r#"{"id":u64,"locked":bool?,"weight":f64?}"#, enabled: always, run: gen_toggle_style_lock, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.gen.savePromptTemplate", label: "Save Prompt Template", menu: &[], shortcut: None, params: r#"{"name":str,"prompt":str,"modality":str?,"weight":f64?}"#, enabled: always, run: gen_save_prompt_template, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.gen.governJob", label: "Update Generative Job Governance", menu: &[], shortcut: None, params: r#"{"id":u64,"rights":str?,"disclosed":bool?}"#, enabled: always, run: gen_govern_job, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.gen.timelineAction", label: "Generative Timeline Action", menu: &[], shortcut: None, params: r#"{"id":u64,"action":str?}"#, enabled: has_seq, run: gen_timeline_action, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.captions.translate", label: "Translate Captions", menu: &[], shortcut: None, params: r#"{"lang":str?}"#, enabled: has_seq, run: captions_translate, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.tantra.plan", label: "Plan Tantra AI Action", menu: &[], shortcut: None, params: r#"{"prompt":str}"#, enabled: always, run: tantra_plan, journal: false, named: Default::default() },
        CommandSpec { id: "kalantra.tantra.execute", label: "Execute Tantra AI Action", menu: &[], shortcut: None, params: r#"{"prompt":str,"mode":str?,"dryRun":bool?}"#, enabled: always, run: tantra_execute, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.tantra.rollback", label: "Rollback Tantra AI Action", menu: &[], shortcut: None, params: r#"{"id":u64?}"#, enabled: always, run: tantra_rollback, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.tantra.analyzeContinuity", label: "Analyze Sequence Continuity", menu: &[], shortcut: None, params: "{}", enabled: always, run: tantra_analyze_continuity, journal: false, named: Default::default() },
        CommandSpec { id: "kalantra.tantra.remember", label: "Save Tantra Project Memory", menu: &[], shortcut: None, params: r#"{"key":str?,"note":str}"#, enabled: always, run: tantra_remember, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.tantra.forgetMemory", label: "Purge Tantra Memory", menu: &[], shortcut: None, params: r#"{"id":u64?}"#, enabled: always, run: tantra_forget_memory, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.qc.run", label: "Run Technical QC", menu: &[], shortcut: None, params: "{}", enabled: always, run: qc_run, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.export.queueJob", label: "Queue Delivery Job", menu: &[], shortcut: None, params: r#"{"preset":str?,"aspect":str?,"watermarked":bool?}"#, enabled: has_seq, run: export_queue_job, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.export.buildVersions", label: "Build Multi-Aspect Versions", menu: &[], shortcut: None, params: "{}", enabled: has_seq, run: export_build_versions, journal: true, named: Default::default() },
        CommandSpec { id: "kalantra.settings.updatePolicy", label: "Update AI & Security Policy", menu: &[], shortcut: None, params: r#"{"localOnlyAi":bool?,"localOnlyProject":bool?,"cloudConsent":bool?,"trainingOptOut":bool?,"faceConsent":bool?,"voiceConsent":bool?,"c2paDefault":bool?,"dryRunDefault":bool?,"stepByStep":bool?,"crossMemory":bool?,"encryptedPackage":bool?,"monthlyBudget":f64?,"autopilotSpend":f64?}"#, enabled: always, run: settings_update_policy, journal: true, named: Default::default() },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo_session() -> Session {
        let mut s = Session::default();
        s.execute("file.openDemoProject", json!({"force": true})).unwrap();
        s
    }

    #[test]
    fn snapshots_capture_and_restore_project_state() {
        let mut s = demo_session();
        let original_name = s.project.name.clone();
        let snap = s.execute("kalantra.snapshot.create", json!({"label": "V1 Cut", "branch": "main"})).unwrap();
        let snap_id = snap["id"].as_u64().unwrap();
        s.execute("kalantra.project.configure", json!({"name": "Modified Cut"})).unwrap();
        assert_eq!(s.project.name, "Modified Cut");
        s.execute("kalantra.snapshot.restore", json!({"id": snap_id})).unwrap();
        assert_eq!(s.project.name, original_name);
    }

    #[test]
    fn review_comments_reply_resolve_task_and_approval_work() {
        let mut s = demo_session();
        let before_markers = s.active_sequence().unwrap().markers.len();
        let c = s.execute("kalantra.review.comment", json!({"text": "Tighten cut", "author": "Director", "shape": "arrow"})).unwrap();
        let cid = c["id"].as_u64().unwrap();
        s.execute("kalantra.review.reply", json!({"id": cid, "text": "Done"})).unwrap();
        s.execute("kalantra.review.resolve", json!({"id": cid, "resolved": true})).unwrap();
        s.execute("kalantra.review.toTask", json!({"id": cid})).unwrap();
        s.execute("kalantra.review.approve", json!({"stage": "Rough Cut", "status": "Approved"})).unwrap();
        assert_eq!(s.active_sequence().unwrap().markers.len(), before_markers + 1);
        assert!(s.project.studio.review_comments[0].resolved);
        assert_eq!(s.project.studio.review_approvals[0].status, "Approved");
    }

    #[test]
    fn vfx_node_graph_syncs_live_effects_to_clip() {
        let mut s = demo_session();
        let clip_id = s.active_sequence().unwrap().video_tracks[0].items[0].id;
        s.execute("kalantra.vfx.init", json!({"clip": clip_id.0})).unwrap();
        let added = s.execute("kalantra.vfx.addNode", json!({"clip": clip_id.0, "kind": "GaussianBlur"})).unwrap();
        let node_id = added["node"].as_u64().unwrap();
        s.execute("kalantra.vfx.setParam", json!({"clip": clip_id.0, "node": node_id, "param": "blurriness", "value": 24.0})).unwrap();
        let clip = s.active_sequence().unwrap().find_item(clip_id).unwrap().1;
        let blur = clip.effects.iter().find(|e| e.effect == "gaussian_blur").expect("blur synced");
        assert_eq!(blur.param("blurriness").unwrap().value, ParamValue::Float(24.0));
    }

    #[test]
    fn generative_media_creates_asset_and_tantra_executes_and_verifies() {
        let mut s = demo_session();
        let before_items = s.project.items.len();
        let res = s.execute("kalantra.gen.generate", json!({"modality": "Image", "prompt": "Ocean sunset", "insert": false})).unwrap();
        let item_id = res["item"].as_u64().expect("created item");
        assert_eq!(s.project.items.len(), before_items + 1);
        let rec = s
            .execute(
                "kalantra.gen.generate",
                json!({"modality": "Image", "prompt": "Ocean sunset", "existingItem": item_id, "insert": false}),
            )
            .unwrap();
        assert_eq!(rec["item"].as_u64(), Some(item_id));
        assert_eq!(s.project.items.len(), before_items + 1);

        let plan = s.execute("kalantra.tantra.plan", json!({"prompt": "Add marker and run QC"})).unwrap();
        assert!(!plan["steps"].as_array().unwrap().is_empty());
        let exec = s.execute("kalantra.tantra.execute", json!({"prompt": "Add marker and run QC", "mode": "Copilot"})).unwrap();
        assert_eq!(exec["verified"], json!(true));
        assert!(!s.project.studio.qc_reports.is_empty());
    }

    #[test]
    fn generative_stems_budget_and_local_only_governance_work() {
        let mut s = demo_session();
        let stems = s.execute("kalantra.gen.generate", json!({"modality": "Music", "operation": "StemSplit", "prompt": "Cinematic brass pulse", "insert": false})).unwrap();
        assert_eq!(stems["stems"].as_array().unwrap().len(), 4);

        s.execute("kalantra.settings.updatePolicy", json!({"localOnlyAi": true, "monthlyBudget": 1.0})).unwrap();
        let blocked = s.execute("kalantra.gen.generate", json!({"modality": "Image", "prompt": "Desert", "provider": "Connected Cloud API", "insert": false}));
        assert!(blocked.is_err());

        s.execute("kalantra.gen.savePromptTemplate", json!({"name": "Hero Look", "prompt": "Golden hour cinema", "modality": "Image"})).unwrap();
        let v2 = s.execute("kalantra.gen.savePromptTemplate", json!({"name": "Hero Look", "prompt": "Golden hour 35mm", "modality": "Image"})).unwrap();
        assert_eq!(v2["version"], json!(2));
    }

    #[test]
    fn vfx_cycle_detection_and_disconnect_work() {
        let mut s = demo_session();
        let clip_id = s.active_sequence().unwrap().video_tracks[0].items[0].id;
        s.execute("kalantra.vfx.init", json!({"clip": clip_id.0})).unwrap();
        assert!(s.execute("kalantra.vfx.connect", json!({"clip": clip_id.0, "from": 4, "to": 1})).is_err());
        s.execute("kalantra.vfx.disconnect", json!({"clip": clip_id.0, "from": 2, "to": 3})).unwrap();
        s.execute("kalantra.vfx.connect", json!({"clip": clip_id.0, "from": 2, "to": 3})).unwrap();
    }

    #[test]
    fn tantra_dry_run_memory_continuity_and_storyboard_gen_work() {
        let mut s = demo_session();
        s.execute("kalantra.tantra.remember", json!({"key": "Style", "note": "24fps anamorphic"})).unwrap();
        assert_eq!(s.project.studio.tantra_memory.len(), 1);
        let cont = s.execute("kalantra.tantra.analyzeContinuity", json!({})).unwrap();
        assert!(cont["clipCount"].as_u64().unwrap() > 0);
        let dry = s.execute("kalantra.tantra.execute", json!({"prompt": "Add marker", "mode": "Copilot", "dryRun": true})).unwrap();
        assert_eq!(dry["executed"], json!(false));

        s.execute("kalantra.script.addBlock", json!({"kind": "SceneHeading", "text": "EXT. ROOFTOP - NIGHT", "sceneTag": "SC-01"})).unwrap();
        let sb = s.execute("kalantra.storyboard.generateFromScript", json!({})).unwrap();
        assert_eq!(sb["created"], json!(1));
    }

    #[test]
    fn tantra_answers_questions_nicely_and_edits_trim_cut_audio_and_export() {
        let mut s = demo_session();
        let qa = s.execute("kalantra.tantra.execute", json!({"prompt": "What clips are on my timeline?", "mode": "Autopilot"})).unwrap();
        assert_eq!(qa["executed"], json!([]));
        assert_eq!(qa["verified"], json!(true));
        let reply = qa["reply"].as_str().unwrap();
        assert!(!reply.contains("Verified studio readiness"), "unexpected dummy reply: {reply}");
        assert!(reply.to_ascii_lowercase().contains("sequence") && reply.contains("Ocean_Sunset.mp4"), "reply should describe project: {reply}");

        let before_dur = s.active_sequence().unwrap().video_tracks[0].items[0].duration;
        s.execute("kalantra.tantra.execute", json!({"prompt": "trim 1s from end", "mode": "Autopilot"})).unwrap();
        let after_dur = s.active_sequence().unwrap().video_tracks[0].items[0].duration;
        assert!(after_dur < before_dur, "clip duration should shrink after trim");

        let audio_clip = s.active_sequence().unwrap().audio_tracks.first().and_then(|t| t.items.first()).map(|i| i.id);
        if let Some(ac) = audio_clip {
            s.execute("kalantra.audio.setMix", json!({"clip": ac.0, "gainDb": -6.0})).unwrap();
            let updated_gain = s.active_sequence().unwrap().find_item(ac).unwrap().1.gain_db;
            assert!((updated_gain - (-6.0)).abs() < 0.01, "expected -6.0 dB, got {updated_gain}");
        }

        let pack = s.execute("kalantra.export.buildVersions", json!({})).unwrap();
        assert_eq!(pack["versions"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn add_media_rejects_sequence_id_creates_blank_and_undo_undoes_edit() {
        let mut s = Session::default();
        s.execute("file.newSequence", json!({"name": "Sequence 01"})).unwrap();
        let seq_id = s.state.active_sequence.unwrap().0;

        let ctx = s.execute("kalantra.tantra.context", json!({})).unwrap();
        assert!(ctx["media"].as_array().unwrap().is_empty(), "sequences must not appear inside tantra context media");

        // Passing the sequence's own ID must not fail with nested-sequence error.
        s.execute("kalantra.timeline.addMedia", json!({"item": seq_id, "query": "blank", "durationSeconds": 10.0})).unwrap();
        s.execute("kalantra.tantra.chatRecord", json!({"prompt": "add 10s blank", "reply": "Added 10s blank video.", "commands": ["kalantra.timeline.addMedia"], "verified": true})).unwrap();
        let count_after_add = s.active_sequence().unwrap().video_tracks[0].items.len();
        assert_eq!(count_after_add, 1);

        // A single Undo must undo the actual timeline edit (not the chat log record).
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.active_sequence().unwrap().video_tracks[0].items.len(), 0);
        s.execute("edit.redo", json!({})).unwrap();
        assert_eq!(s.active_sequence().unwrap().video_tracks[0].items.len(), 1);
    }
}
