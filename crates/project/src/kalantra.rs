//! Kalantra Studio project-persisted data: versioning/snapshots, frame-accurate review &
//! approvals, Fusion-style VFX node graphs, screenplay/storyboard breakdown, generative media
//! provenance, Tantra AI audit log, and technical QC reports.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ClipId;

/// A named project revision snapshot or branch checkpoint.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectRevision {
    pub id: u64,
    pub label: String,
    pub branch: String,
    pub created_unix: u64,
    pub notes: String,
    pub sequence_count: usize,
    pub clip_count: usize,
    pub snapshot_json: String,
}

/// Visual markup attached to a frame review comment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewAnnotation {
    /// `"arrow"` | `"rect"` | `"circle"` | `"pin"`
    pub shape: String,
    /// Normalized 0..1 coordinates on the frame.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color_hex: String,
}

/// A threaded reply on a review comment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewReply {
    pub id: u64,
    pub author: String,
    pub text: String,
    pub created_unix: u64,
}

/// A frame-accurate or range-based collaboration comment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewComment {
    pub id: u64,
    pub author: String,
    pub time_ticks: i64,
    pub end_ticks: Option<i64>,
    pub text: String,
    pub category: String,
    pub pinned: bool,
    pub resolved: bool,
    pub created_unix: u64,
    pub annotation: Option<ReviewAnnotation>,
    pub replies: Vec<ReviewReply>,
    pub task_created: bool,
}

/// Approval state for a review milestone (Rough Cut, Fine Cut, Final Master).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewApproval {
    pub id: u64,
    pub stage: String,
    /// `"Pending"` | `"Approved"` | `"Changes Requested"`
    pub status: String,
    pub reviewer: String,
    pub notes: String,
    pub updated_unix: u64,
}

/// Node type in the VFX / Fusion compositing studio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VfxNodeKind {
    #[default]
    MediaIn,
    Transform,
    ColorCorrect,
    GaussianBlur,
    Glow,
    ChromaKey,
    PolygonMask,
    LensDistort,
    DepthBlur,
    Merge,
    Camera3D,
    Light3D,
    MediaOut,
}

impl VfxNodeKind {
    pub const ALL: [VfxNodeKind; 13] = [
        VfxNodeKind::MediaIn,
        VfxNodeKind::Transform,
        VfxNodeKind::ColorCorrect,
        VfxNodeKind::GaussianBlur,
        VfxNodeKind::Glow,
        VfxNodeKind::ChromaKey,
        VfxNodeKind::PolygonMask,
        VfxNodeKind::LensDistort,
        VfxNodeKind::DepthBlur,
        VfxNodeKind::Merge,
        VfxNodeKind::Camera3D,
        VfxNodeKind::Light3D,
        VfxNodeKind::MediaOut,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MediaIn => "MediaIn",
            Self::Transform => "Transform",
            Self::ColorCorrect => "ColorCorrect",
            Self::GaussianBlur => "Blur",
            Self::Glow => "Glow",
            Self::ChromaKey => "ChromaKey",
            Self::PolygonMask => "PolygonMask",
            Self::LensDistort => "LensDistort",
            Self::DepthBlur => "DepthBlur",
            Self::Merge => "Merge",
            Self::Camera3D => "Camera3D",
            Self::Light3D => "Light3D",
            Self::MediaOut => "MediaOut",
        }
    }

    pub fn effect_id(self) -> Option<&'static str> {
        match self {
            Self::GaussianBlur => Some("gaussian_blur"),
            Self::Glow => Some("glow"),
            Self::ChromaKey => Some("ultra_key"),
            Self::ColorCorrect => Some("lumetri"),
            Self::LensDistort => Some("lens_distortion"),
            Self::DepthBlur => Some("directional_blur"),
            _ => None,
        }
    }
}

/// A compositing node inside a clip's VFX node graph.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VfxNode {
    pub id: u64,
    pub kind: VfxNodeKind,
    pub label: String,
    pub pos: [f32; 2],
    pub enabled: bool,
    pub params: BTreeMap<String, f64>,
}

/// Directed edge between two VFX nodes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VfxEdge {
    pub from_node: u64,
    pub to_node: u64,
}

/// A tracked 2D/planar point in clip-relative coordinates.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackerPoint {
    pub id: u64,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub confidence: f32,
    pub stabilized: bool,
}

/// Node-based compositing graph for a timeline clip.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VfxNodeGraph {
    pub nodes: Vec<VfxNode>,
    pub edges: Vec<VfxEdge>,
    pub next_node_id: u64,
    pub active_exr_aov: String,
    pub tracker_points: Vec<TrackerPoint>,
}

impl VfxNodeGraph {
    /// Builds a clean starter Fusion pipeline: MediaIn -> Transform -> ColorCorrect -> MediaOut.
    pub fn default_pipeline() -> Self {
        let mut transform_params = BTreeMap::new();
        transform_params.insert("scale".into(), 100.0);
        transform_params.insert("rotation".into(), 0.0);
        transform_params.insert("opacity".into(), 100.0);
        let mut color_params = BTreeMap::new();
        color_params.insert("exposure".into(), 0.0);
        color_params.insert("contrast".into(), 0.0);
        color_params.insert("saturation".into(), 100.0);
        Self {
            nodes: vec![
                VfxNode { id: 1, kind: VfxNodeKind::MediaIn, label: "MediaIn1".into(), pos: [40.0, 120.0], enabled: true, params: BTreeMap::new() },
                VfxNode { id: 2, kind: VfxNodeKind::Transform, label: "Transform1".into(), pos: [210.0, 120.0], enabled: true, params: transform_params },
                VfxNode { id: 3, kind: VfxNodeKind::ColorCorrect, label: "ColorCorrect1".into(), pos: [380.0, 120.0], enabled: true, params: color_params },
                VfxNode { id: 4, kind: VfxNodeKind::MediaOut, label: "MediaOut1".into(), pos: [550.0, 120.0], enabled: true, params: BTreeMap::new() },
            ],
            edges: vec![VfxEdge { from_node: 1, to_node: 2 }, VfxEdge { from_node: 2, to_node: 3 }, VfxEdge { from_node: 3, to_node: 4 }],
            next_node_id: 5,
            active_exr_aov: "RGBA".into(),
            tracker_points: Vec::new(),
        }
    }
}

/// A screenplay or commercial script block.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenplayBlock {
    pub id: u64,
    /// `"SceneHeading"` | `"Action"` | `"Character"` | `"Dialogue"` | `"Parenthetical"` | `"Transition"`
    pub kind: String,
    pub text: String,
    pub scene_tag: String,
    pub characters: Vec<String>,
    pub est_seconds: f64,
}

/// A storyboard / shot-list panel linked to project scenes and media.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoryboardPanel {
    pub id: u64,
    pub scene_number: String,
    pub shot_number: String,
    pub title: String,
    pub camera_angle: String,
    pub shot_size: String,
    pub duration_sec: f64,
    pub notes: String,
    pub annotation: String,
    pub approved: bool,
    pub linked_item: Option<u64>,
    pub color_hex: String,
}

/// Screenplay + breakdown + storyboard container.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenplayDoc {
    pub title: String,
    pub format: String,
    pub blocks: Vec<ScreenplayBlock>,
    pub storyboard: Vec<StoryboardPanel>,
}

/// Modality of a Generative Media Studio request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenModality {
    #[default]
    Image,
    Video,
    Music,
    Voiceover,
    GenerativeFill,
}

impl GenModality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Image => "Image",
            Self::Video => "Video",
            Self::Music => "Music & Score",
            Self::Voiceover => "Voiceover & Speech",
            Self::GenerativeFill => "Generative Fill / Remove",
        }
    }
}

/// A generative media job with operation, lineage, cost, rights, and provenance tracking.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GenMediaJob {
    pub id: u64,
    pub modality: GenModality,
    /// Specific workflow action: `"Generate"`, `"Variation"`, `"Upscale"`, `"Restyle"`, `"Outpaint"`,
    /// `"Extend"`, `"Continue"`, `"Reframe"`, `"Remix"`, `"StemSplit"`, `"Adapt"`, `"Translate"`,
    /// `"Dub"`, `"Retime"`, `"EmotionShape"`, `"ObjectRemove"`, `"ObjectReplace"`,
    /// `"ObjectExtend"`, `"ObjectReconstruct"`, `"ObjectRelight"`.
    pub operation: String,
    pub prompt: String,
    pub provider: String,
    pub model: String,
    pub aspect: String,
    pub duration_sec: f64,
    pub cost_credits: f64,
    pub status: String,
    pub provenance: String,
    /// `"Approved"` | `"Pending"` | `"Restricted"`
    pub rights_status: String,
    pub ai_disclosed: bool,
    pub parent_job: Option<u64>,
    pub style_profile_ids: Vec<u64>,
    pub output_item: Option<u64>,
    pub stem_items: Vec<u64>,
    pub created_unix: u64,
}

/// Saved & versioned prompt template for Generative Media conditioning.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PromptTemplate {
    pub id: u64,
    pub name: String,
    pub modality: GenModality,
    pub prompt: String,
    pub version: u32,
    pub weight: f64,
}

/// Character, wardrobe, visual style, or brand voice consistency reference.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StyleProfile {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub reference_notes: String,
    pub locked: bool,
    pub weight: f64,
}

/// Production metadata attached to an ingested media item (Page 03).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaProdMeta {
    pub reel: String,
    pub roll: String,
    pub scene: String,
    pub take: String,
    pub slate: String,
    pub sound_roll: String,
    pub camera_lut: String,
    pub lens_info: String,
    pub timecode_mode: String,
    pub checksum_sha256: String,
    pub checksum_verified: bool,
    pub debayer_quality: String,
    pub raw_exposure: f32,
    pub raw_wb: f32,
    pub gyro_stabilized: bool,
    pub gps_tag: String,
    pub spanned_group: String,
}

/// Collaborator role and media access policy (Page 04).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CollaboratorRole {
    pub id: u64,
    pub name: String,
    pub role: String,
    pub can_download: bool,
    pub restricted: bool,
    pub expires_label: String,
}

/// Named look preset saved in Color Studio (Page 07).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorLookPreset {
    pub id: u64,
    pub name: String,
    pub exposure: f64,
    pub contrast: f64,
    pub temperature: f64,
    pub tint: f64,
    pub saturation: f64,
}

/// Saved reusable effect macro / stack preset (Page 06).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectMacro {
    pub id: u64,
    pub name: String,
    pub category: String,
    pub effect_ids: Vec<String>,
    pub favorite: bool,
}

/// Tantra project-scoped memory entry (Page 14).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TantraMemoryItem {
    pub id: u64,
    pub key: String,
    pub note: String,
    pub scope: String,
}

/// Governance, safety, and autonomy policy for Tantra AI and Generative Media (Pages 12, 14, 16).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StudioGovernance {
    pub local_only_ai: bool,
    pub local_only_project: bool,
    pub cloud_consent_granted: bool,
    pub training_opt_out: bool,
    pub face_search_consent: bool,
    pub voice_clone_consent: bool,
    pub c2pa_disclosure_default: bool,
    pub monthly_budget_usd: f64,
    pub autopilot_spend_limit_usd: f64,
    pub autopilot_time_limit_sec: u32,
    pub workspace_allowlist: Vec<String>,
    pub cross_project_memory: bool,
    pub dry_run_default: bool,
    pub step_by_step_default: bool,
    pub encrypted_package: bool,
    pub data_retention_days: u32,
}

impl Default for StudioGovernance {
    fn default() -> Self {
        Self {
            local_only_ai: false,
            local_only_project: false,
            cloud_consent_granted: true,
            training_opt_out: true,
            face_search_consent: false,
            voice_clone_consent: false,
            c2pa_disclosure_default: true,
            monthly_budget_usd: 50.0,
            autopilot_spend_limit_usd: 15.0,
            autopilot_time_limit_sec: 120,
            workspace_allowlist: vec!["Edit".into(), "Color".into(), "Audio".into(), "Captions".into(), "Export".into()],
            cross_project_memory: false,
            dry_run_default: false,
            step_by_step_default: false,
            encrypted_package: false,
            data_retention_days: 30,
        }
    }
}

/// Project metadata and naming rules (Page 02).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectMeta {
    pub director: String,
    pub client: String,
    pub production_code: String,
    pub reel_prefix: String,
    pub naming_pattern: String,
}

/// Export batch queue entry (Page 15).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportQueueItem {
    pub id: u64,
    pub sequence_name: String,
    pub preset: String,
    pub aspect: String,
    pub status: String,
    pub checksum: String,
    pub watermarked: bool,
}

/// Tantra AI autonomy mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TantraMode {
    Assistant,
    #[default]
    Copilot,
    Autopilot,
}

impl TantraMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Assistant => "Assistant",
            Self::Copilot => "Copilot",
            Self::Autopilot => "Autopilot",
        }
    }
}

/// Audit log record of a Tantra AI plan/execution.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TantraAuditEntry {
    pub id: u64,
    pub timestamp_unix: u64,
    pub mode: TantraMode,
    pub prompt: String,
    pub intent: String,
    pub steps: Vec<String>,
    pub commands_executed: Vec<String>,
    pub cost_est_usd: f64,
    pub time_est_sec: f64,
    pub risk_score: String,
    pub dry_run: bool,
    pub verified: bool,
    pub rolled_back: bool,
    pub summary: String,
}

/// One technical QC finding on a sequence or exported deliverable.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QcIssue {
    pub kind: String,
    pub severity: String,
    pub time_ticks: i64,
    pub message: String,
}

/// Automated QC scan report for mastering and delivery.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QcReport {
    pub id: u64,
    pub sequence_name: String,
    pub timestamp_unix: u64,
    pub integrated_lufs: f64,
    pub true_peak_db: f64,
    pub black_frames: usize,
    pub frozen_frames: usize,
    pub caption_issues: usize,
    pub passed: bool,
    pub sha256: String,
    pub issues: Vec<QcIssue>,
}

/// Complete Kalantra studio data persisted alongside the project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KalantraStudioData {
    pub active_branch: String,
    pub template_name: Option<String>,
    pub project_meta: ProjectMeta,
    pub revisions: Vec<ProjectRevision>,
    pub review_comments: Vec<ReviewComment>,
    pub review_approvals: Vec<ReviewApproval>,
    pub collaborators: Vec<CollaboratorRole>,
    pub review_download_allowed: bool,
    pub node_graphs: BTreeMap<ClipId, VfxNodeGraph>,
    pub screenplay: ScreenplayDoc,
    pub gen_jobs: Vec<GenMediaJob>,
    pub prompt_templates: Vec<PromptTemplate>,
    pub style_profiles: Vec<StyleProfile>,
    pub color_looks: Vec<ColorLookPreset>,
    pub effect_macros: Vec<EffectMacro>,
    pub tantra_history: Vec<TantraAuditEntry>,
    pub tantra_memory: Vec<TantraMemoryItem>,
    pub governance: StudioGovernance,
    pub qc_reports: Vec<QcReport>,
    pub export_queue: Vec<ExportQueueItem>,
    pub media_tags: BTreeMap<u64, Vec<String>>,
    pub media_meta: BTreeMap<u64, MediaProdMeta>,
    pub watch_folders: Vec<String>,
    pub next_studio_id: u64,
    #[serde(default, skip)]
    pub ui_queue: Vec<String>,
}

impl KalantraStudioData {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn alloc_studio_id(&mut self) -> u64 {
        self.next_studio_id = self.next_studio_id.saturating_add(1).max(1);
        self.next_studio_id
    }
}
