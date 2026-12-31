//! Monotonic application observations. An eligible submission needs an
//! independently correlated presentation before it becomes display evidence.
use crate::{
    measurement::schema::Counts,
    profiles::{Action, Scenario},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Write},
    time::Duration,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Loading,
    Positioning,
    Navigation,
    Stationary,
    Editing,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Observation {
    pub at_ns: u64,
    pub scenario: Scenario,
    /// Zero is the warmup. The cold load shares its log with the warmup.
    pub repetition: u32,
    pub phase: Phase,
    #[serde(flatten)]
    pub data: Event,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PreparationSample {
    pub submitted: u64,
    pub completed: u64,
    pub discarded: u64,
    pub worker_ns: u64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct OverlaySample {
    pub completed: u64,
    pub discarded: u64,
    pub worker_ns: u64,
    pub raster_submissions: u64,
    pub contributing_sectors: usize,
    pub contributing_objects: usize,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Phase,
    Clock {
        unix_ns: u64,
        bracket_ns: u64,
        qpc: u64,
        qpc_bracket: u64,
        qpc_frequency: u64,
        qpc_unix_ns: u64,
    },
    Frame {
        frame: u64,
        #[serde(default)]
        ui_started_ns: Option<u64>,
        phase_ns: u64,
        counts: Counts,
        pending_object_batches: usize,
        upload_bytes: u64,
        #[serde(default)]
        preparation: Option<PreparationSample>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        overlay: Option<OverlaySample>,
        tracked_cpu_bytes: u64,
        tracked_gpu_bytes: u64,
        resident_cpu_bytes: Option<u64>,
        full_detail: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        edited_representation: bool,
        detail_budget_limited: bool,
        #[serde(default)]
        visual_inputs: [Option<usize>; 2],
    },
    Input {
        input: usize,
        scheduled_ms: u32,
        action: Action,
        expected: u64,
        picked: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        picked_revision: Option<u64>,
    },
    VisualCandidate {
        input: usize,
        frame: u64,
    },
    Edit {
        object: u64,
        old_before: Option<u64>,
        old_after: Option<u64>,
        new_after: Option<u64>,
        selected_before: Option<u64>,
        selected_after: Option<u64>,
    },
    End {
        valid_protocol: bool,
        incidents: Vec<String>,
    },
}

pub fn write(output: &mut impl Write, observation: &Observation) -> io::Result<()> {
    serde_json::to_writer(&mut *output, observation)?;
    output.write_all(b"\n")
}

pub fn nanos(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}
