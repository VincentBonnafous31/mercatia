//! Evidence schema. Submission times alone cannot establish presentation.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    Passed,
    Failed,
    Unmeasured,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Criterion {
    pub id: String,
    pub verdict: Verdict,
    pub evidence: Vec<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresentationEvidence {
    pub original_trace: String,
    pub instrument: String,
    pub clock_mapping: String,
    pub clock_uncertainty_ns: u64,
    pub lost_events: u64,
    pub unmatched_frames: u64,
    pub dropped_frames: u64,
    pub displayed_frames: u64,
    pub input_to_display_ns: Vec<u64>,
    pub display_intervals_ns: Vec<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Counts {
    pub source_vertices: u64,
    pub source_zones: u64,
    pub source_quads: u64,
    pub visible_zones: u64,
    pub visible_quads: u64,
    #[serde(alias = "displayed_vertices")]
    pub submitted_vertices: u64,
    #[serde(default)]
    pub submitted_objects: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    pub tracked_cpu_bytes: u64,
    pub tracked_gpu_bytes: u64,
    pub resident_cpu_bytes: Option<u64>,
    pub resident_gpu_bytes: Option<u64>,
    pub unavailable_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pass {
    pub scenario: String,
    pub repetition: u32,
    pub seed: u64,
    pub warmup_ns: u64,
    pub navigation_ns: u64,
    pub stop_ns: u64,
    pub counts: Counts,
    pub presentation: Option<PresentationEvidence>,
    pub memory: Memory,
    pub criteria: Vec<Criterion>,
    pub incidents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub schema_version: u32,
    pub system: String,
    pub gpu: String,
    pub backend: String,
    pub environment: String,
    pub versions: Vec<String>,
    pub physical_viewport: [u32; 2],
    pub passes: Vec<Pass>,
}
