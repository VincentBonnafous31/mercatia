//! Qualification of presentation rows correlated with application frames.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClockCorrelation {
    pub method: String,
    pub anchors: u32,
    pub max_error_ns: u64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    pub frame: u64,
    /// Application monotonic epoch, after correlation. Null means explicitly dropped.
    pub displayed_ns: Option<u64>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    pub instrument: String,
    pub raw_capture: String,
    pub clock: ClockCorrelation,
    pub lost_events: u64,
    pub start_ns: u64,
    pub stop_ns: u64,
    pub frames: Vec<Display>,
}

#[derive(Debug)]
pub struct Qualified {
    pub dropped: usize,
    /// Application frame number and effective display time in presentation order.
    pub displayed: Vec<(u64, u64)>,
}

/// Check full coverage, unique matching, clock accuracy, ordering and recorded losses.
/// The application frame tuples carry the frame number and monotonic submission time.
pub fn validate(
    trace: &Trace,
    submissions: &[(u64, u64)],
    from_ns: u64,
    until_ns: u64,
) -> Result<Qualified, &'static str> {
    if trace.instrument.trim().is_empty() || trace.raw_capture.trim().is_empty() {
        return Err("Missing instrument or raw trace");
    }
    if trace.lost_events != 0 {
        return Err("The instrument reported lost events");
    }
    if trace.clock.anchors < 2
        || trace.clock.max_error_ns > 2_000_000
        || trace.clock.method.trim().is_empty()
    {
        return Err("Presentation clock correlation is missing or too uncertain");
    }
    if trace.start_ns > from_ns
        || trace.stop_ns < until_ns
        || from_ns >= until_ns
        || submissions.is_empty()
    {
        return Err("Incomplete presentation time coverage");
    }
    if submissions
        .windows(2)
        .any(|pair| pair[0].0 >= pair[1].0 || pair[0].1 > pair[1].1)
    {
        return Err("Application frame sequence is duplicated or out of order");
    }
    let rows: BTreeMap<_, _> = trace
        .frames
        .iter()
        .map(|row| (row.frame, row.displayed_ns))
        .collect();
    if rows.len() != trace.frames.len() || rows.len() != submissions.len() {
        return Err("Missing or duplicate frame matches");
    }
    let mut displayed = Vec::new();
    let mut dropped = 0;
    for &(frame, submitted) in submissions {
        match rows.get(&frame) {
            Some(Some(time))
                if *time >= submitted
                    && *time >= trace.start_ns
                    && *time <= trace.stop_ns
                    && displayed
                        .last()
                        .is_none_or(|&(_, previous)| previous < *time) =>
            {
                displayed.push((frame, *time));
            }
            Some(Some(_)) => {
                return Err(
                    "Display time precedes submission, violates ordering or falls outside capture",
                );
            }
            Some(None) => dropped += 1,
            None => return Err("Missing frame match"),
        }
    }
    Ok(Qualified { dropped, displayed })
}
