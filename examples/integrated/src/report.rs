//! Campaign reporting. Host submissions and instrumented displays are separate evidence.
use crate::{
    measurement::{
        events::{Event, Observation, Phase},
        presentation::{self, Qualified, Trace},
        schema::{Criterion, Memory, Verdict},
    },
    profiles::{Action, Interaction, Scenario},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{BufRead, BufReader, Write},
    path::{Component, Path},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const SECOND: u64 = 1_000_000_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_needs_a_correct_identity_and_a_conservative_deadline() {
        let inputs = BTreeMap::from([
            (0, (1_000, Action::Hover, true)),
            (1, (1_000, Action::Hover, true)),
            (2, (1_000, Action::Hover, false)),
            (3, (1_000, Action::Hover, true)),
            (4, (1_000, Action::Hover, true)),
            (5, (1_000, Action::Click, true)),
        ]);
        let feedback = BTreeMap::from([
            (0, 100_000_900),
            (1, 100_000_901),
            (2, 1_500),
            (4, 999),
            (5, 1_500),
        ]);
        let hover = feedback_stats(&inputs, &feedback, Action::Hover, 100);
        assert_eq!(hover.total, 5);
        assert_eq!(hover.within_100_ms, 1);
        assert_eq!(hover.p95_ns, None);
        let click = feedback_stats(&inputs, &feedback, Action::Click, 100);
        assert_eq!(click.within_100_ms, 1);
        assert_eq!(click.p95_ns, Some(600));
    }
}

#[derive(Debug, Serialize)]
pub struct Pacing {
    pub frames: usize,
    pub mean_fps: f64,
    pub median_ns: Option<u64>,
    pub p95_ns: Option<u64>,
    pub p99_ns: Option<u64>,
}

impl Pacing {
    pub fn meets_target(&self) -> bool {
        self.mean_fps >= 60.0 && self.p95_ns.is_some_and(|p95| p95 <= 20_000_000)
    }
}

pub fn pacing(display_times: &[u64], start: u64, end: u64) -> Option<Pacing> {
    if start >= end || display_times.windows(2).any(|pair| pair[0] >= pair[1]) {
        return None;
    }
    let times = display_times.partition_point(|time| *time < start)
        ..display_times.partition_point(|time| *time < end);
    let frames = times.len();
    let mut intervals: Vec<_> = display_times[times]
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .collect();
    intervals.sort_unstable();
    Some(Pacing {
        frames,
        mean_fps: frames as f64 * SECOND as f64 / (end - start) as f64,
        median_ns: percentile(&intervals, 50),
        p95_ns: percentile(&intervals, 95),
        p99_ns: percentile(&intervals, 99),
    })
}

fn percentile(sorted: &[u64], percent: usize) -> Option<u64> {
    if sorted.is_empty() {
        return None;
    }
    Some(sorted[(sorted.len() * percent).div_ceil(100) - 1])
}

pub fn timing_verdict(valid_protocol: bool, result: Option<bool>) -> Verdict {
    match (valid_protocol, result) {
        (true, Some(true)) => Verdict::Passed,
        (true, Some(false)) => Verdict::Failed,
        _ => Verdict::Unmeasured,
    }
}

#[derive(Deserialize)]
struct Manifest {
    schema_version: u32,
    #[serde(default)]
    render_mode: Option<String>,
    os: String,
    gpu: String,
    driver: String,
    backend: String,
    seed: u64,
    optimized: bool,
    physical_viewport: [u32; 2],
    scenarios: Vec<Scenario>,
}

#[derive(Deserialize)]
struct ProfileEvidence {
    generator_version: u32,
    scenario: Scenario,
    seed: u64,
    interactions: Vec<Interaction>,
}

#[derive(Serialize)]
struct PhaseStats {
    phase: Phase,
    duration_ns: Option<u64>,
    submitted_frames: usize,
    memory: Option<MemoryRange>,
}

#[derive(Serialize)]
struct MemoryRange {
    first: Memory,
    peak: Memory,
    last: Memory,
}

#[derive(Serialize)]
struct Segment {
    seconds: [u32; 2],
    submitted_frames: usize,
    presentation: Option<Pacing>,
}

#[derive(Serialize)]
struct PassReport {
    repetition: u32,
    valid_protocol: bool,
    input_total: usize,
    input_matches: usize,
    visual_candidate_count: usize,
    navigation_pacing: Option<Pacing>,
    navigation_segments: Vec<Segment>,
    observed_dropped_frames: Option<usize>,
    hover_latency_p95_ns: Option<u64>,
    click_latency_p95_ns: Option<u64>,
    hover_within_100_ms: Option<usize>,
    click_within_100_ms: Option<usize>,
    first_full_detail_submission_ns: Option<u64>,
    full_detail_display_ns: Option<u64>,
    edited_display_ns: Option<u64>,
    phases: Vec<PhaseStats>,
    criteria: Vec<Criterion>,
    incidents: Vec<String>,
}

struct FeedbackStats {
    total: usize,
    within_100_ms: usize,
    p95_ns: Option<u64>,
}

fn feedback_stats(
    inputs: &BTreeMap<usize, (u64, Action, bool)>,
    first_feedback: &BTreeMap<usize, u64>,
    kind: Action,
    uncertainty: u64,
) -> FeedbackStats {
    let mut values: Vec<_> = inputs
        .iter()
        .filter(|(_, (_, action, _))| *action == kind)
        .map(|(input, (at, _, correct))| {
            correct
                .then(|| first_feedback.get(input))
                .flatten()
                .and_then(|time| time.checked_sub(*at))
                .map_or(u64::MAX, |ns| ns.saturating_add(uncertainty))
        })
        .collect();
    values.sort_unstable();
    FeedbackStats {
        total: values.len(),
        within_100_ms: values.partition_point(|&ns| ns <= 100_000_000),
        p95_ns: percentile(&values, 95).filter(|&value| value != u64::MAX),
    }
}

#[derive(Serialize)]
struct ScenarioReport {
    scenario: Scenario,
    passes: Vec<PassReport>,
    criteria: Vec<Criterion>,
}

const PHASES: [Phase; 5] = [
    Phase::Loading,
    Phase::Positioning,
    Phase::Navigation,
    Phase::Stationary,
    Phase::Editing,
];

fn source_load(counts: &crate::measurement::schema::Counts) -> bool {
    counts.source_zones == 5000
        && counts.source_quads == 50000
        && counts.source_vertices == 1_000_000
}

pub fn write_report(input: &Path, mut output: impl Write) -> Result<()> {
    let manifest: Manifest = serde_json::from_reader(File::open(input.join("manifest.json"))?)?;
    if manifest.schema_version != 1 {
        return Err("unsupported campaign manifest".into());
    }
    let render_mode = manifest.render_mode.as_deref().unwrap_or("s5");
    render_mode.parse::<mercatia_wgpu::renderer::RenderMode>()?;
    let profiles: Vec<_> = [Scenario::B, Scenario::A, Scenario::C]
        .into_iter()
        .filter(|scenario| manifest.scenarios.contains(scenario))
        .map(|scenario| {
            analyze_scenario(
                input,
                scenario,
                manifest.optimized && manifest.physical_viewport == [1920, 1080],
                manifest.seed,
            )
        })
        .collect();
    let report = serde_json::json!({
        "schema_version": 1, "system": manifest.os, "gpu": manifest.gpu, "driver": manifest.driver,
        "backend": manifest.backend, "seed": manifest.seed, "optimized": manifest.optimized,
        "render_mode": render_mode,
        "physical_viewport": manifest.physical_viewport, "scenarios": profiles,
    });
    serde_json::to_writer_pretty(&mut output, &report)?;
    output.write_all(b"\n")?;
    Ok(())
}

fn read_pass(input: &Path, scenario: Scenario, repetition: u32) -> Result<Vec<Observation>> {
    let path = input.join(format!("{scenario:?}-{repetition}.jsonl"));
    let mut observations = Vec::new();
    for line in BufReader::new(File::open(path)?).lines() {
        observations.push(serde_json::from_str::<Observation>(&line?)?);
    }
    if observations
        .iter()
        .any(|entry| entry.scenario != scenario || entry.repetition != repetition)
        || observations
            .windows(2)
            .any(|pair| pair[0].at_ns > pair[1].at_ns)
    {
        return Err("Pass identity or timestamp order is invalid".into());
    }
    Ok(observations)
}

fn analyze_scenario(
    input: &Path,
    scenario: Scenario,
    reference_build: bool,
    seed: u64,
) -> ScenarioReport {
    let recipe = File::open(input.join(format!("profile-{scenario:?}.json")))
        .map_err(|error| error.to_string())
        .and_then(|file| {
            serde_json::from_reader::<_, ProfileEvidence>(file).map_err(|error| error.to_string())
        })
        .and_then(|recipe| {
            if recipe.scenario != scenario
                || recipe.seed != seed
                || recipe.generator_version != 1
                || recipe.interactions.len() != 90
            {
                Err("Profile recipe does not match the campaign".to_string())
            } else {
                Ok(recipe.interactions)
            }
        });
    let passes: Vec<_> = (0..=3)
        .map(|repetition| {
            let (entries, mut incidents) = match read_pass(input, scenario, repetition) {
                Ok(entries) => (entries, vec![]),
                Err(error) => (vec![], vec![error.to_string()]),
            };
            if let Err(error) = &recipe {
                incidents.push(error.clone());
            }
            analyze_pass(
                input,
                (scenario, repetition),
                &entries,
                recipe.as_deref().unwrap_or(&[]),
                reference_build,
                incidents,
            )
        })
        .collect();
    let criteria = ["SC-003", "SC-005", "SC-006", "SC-007"]
        .into_iter()
        .map(|id| {
            let measured = &passes[1..];
            let results = measured
                .iter()
                .filter_map(|pass| pass.criteria.iter().find(|criterion| criterion.id == id));
            let verdicts: Vec<_> = results.map(|criterion| criterion.verdict).collect();
            let verdict = if verdicts.contains(&Verdict::Failed) {
                Verdict::Failed
            } else if verdicts == [Verdict::Passed; 3] {
                Verdict::Passed
            } else {
                Verdict::Unmeasured
            };
            criterion(
                id,
                verdict,
                "Three measured passes are evaluated separately.",
            )
        })
        .collect();
    ScenarioReport {
        scenario,
        passes,
        criteria,
    }
}

fn analyze_pass(
    input: &Path,
    (scenario, repetition): (Scenario, u32),
    entries: &[Observation],
    recipe: &[Interaction],
    reference_build: bool,
    mut incidents: Vec<String>,
) -> PassReport {
    let phase_start = |phase| {
        entries
            .iter()
            .find(|entry| entry.phase == phase && matches!(entry.data, Event::Phase))
            .map(|entry| entry.at_ns)
    };
    let end = entries.last().and_then(|entry| match &entry.data {
        Event::End {
            valid_protocol,
            incidents: pass_incidents,
        } => {
            incidents.extend(pass_incidents.iter().cloned());
            Some(*valid_protocol)
        }
        _ => None,
    });
    let navigation_start = phase_start(Phase::Navigation);
    let stop = phase_start(Phase::Stationary);
    let edit_start = phase_start(Phase::Editing);
    let enough_time =
        navigation_start
            .zip(stop)
            .zip(edit_start)
            .is_some_and(|((nav, stop), edit)| {
                stop.saturating_sub(nav) >= 60 * SECOND && edit.saturating_sub(stop) >= 5 * SECOND
            });
    let mut submissions = Vec::new();
    let mut editing = Vec::new();
    let mut edit_closing_ns = None;
    let mut edited_frames = BTreeSet::new();
    let mut nav_submissions = Vec::new();
    let mut inputs = BTreeMap::new();
    let mut candidate_inputs = BTreeSet::new();
    let mut visible_by_frame = BTreeMap::new();
    let mut stationary_detail_frames = BTreeSet::new();
    let mut first_full_detail_submission_ns = None;
    let mut edit_ok = None;
    let mut counts_valid = true;
    let mut schedule_valid = recipe.len() == 90;
    for entry in entries {
        match &entry.data {
            Event::Frame {
                frame,
                counts,
                full_detail,
                visual_inputs,
                edited_representation,
                ui_started_ns,
                ..
            } => {
                if matches!(entry.phase, Phase::Navigation | Phase::Stationary) {
                    submissions.push((*frame, entry.at_ns));
                }
                if entry.phase == Phase::Editing {
                    editing.push((*frame, entry.at_ns));
                    edit_closing_ns = *ui_started_ns;
                    if *edited_representation {
                        edited_frames.insert(*frame);
                    }
                }
                if entry.phase == Phase::Navigation {
                    nav_submissions.push(entry.at_ns);
                    counts_valid &= source_load(counts)
                        && (scenario != Scenario::A
                            || (counts.visible_zones >= 4000 && counts.visible_quads >= 40000));
                }
                if entry.phase == Phase::Stationary && *full_detail {
                    stationary_detail_frames.insert(*frame);
                    first_full_detail_submission_ns = first_full_detail_submission_ns
                        .or(stop.and_then(|stop| entry.at_ns.checked_sub(stop)));
                }
                visible_by_frame.insert(*frame, *visual_inputs);
            }
            Event::Input {
                input,
                scheduled_ms,
                action,
                expected,
                picked,
                ..
            } => {
                schedule_valid &= entry.phase == Phase::Navigation
                    && *input == inputs.len()
                    && recipe.get(*input).is_some_and(|planned| {
                        planned.at_ms == *scheduled_ms
                            && planned.action == *action
                            && planned.expected_id == *expected
                    });
                inputs.insert(*input, (entry.at_ns, *action, Some(*expected) == *picked));
            }
            Event::VisualCandidate { input, .. } => {
                candidate_inputs.insert(*input);
            }
            Event::Edit {
                object,
                old_before,
                old_after,
                new_after,
                selected_before,
                selected_after,
            } => {
                let expected = Some(*object);
                edit_ok = Some(
                    *old_before == expected
                        && *old_after != expected
                        && *new_after == expected
                        && *selected_before == expected
                        && *selected_after == expected,
                );
            }
            _ => {}
        }
    }
    let input_matches = inputs.values().filter(|(_, _, success)| *success).count();
    let total_hovers = inputs
        .values()
        .filter(|(_, action, _)| *action == Action::Hover)
        .count();
    let total_clicks = inputs.len() - total_hovers;
    let valid_protocol = end == Some(true)
        && counts_valid
        && schedule_valid
        && enough_time
        && !nav_submissions.is_empty()
        && total_hovers == 60
        && total_clicks == 30
        && inputs.keys().copied().eq(0..90)
        && submissions.windows(2).all(|pair| pair[0].0 < pair[1].0);
    if !valid_protocol && incidents.is_empty() {
        incidents.push(
            "Pass incomplete or incompatible with the required load, phases or input schedule"
                .into(),
        );
    }
    let mut uncertainty = 0;
    let mut presentation_reason =
        "Presentation capture and exact frame correlation unavailable".to_string();
    let trace = inputs_trace(
        input,
        &format!("{scenario:?}-{repetition}-presentation.json"),
        &submissions,
        navigation_start,
        edit_start,
    );
    let qualified = match trace {
        Ok(Some((qualified, error))) => {
            uncertainty = error;
            presentation_reason = "Qualified display evidence".into();
            Some(qualified)
        }
        Ok(None) => None,
        Err(error) => {
            presentation_reason = error.to_string();
            incidents.push(presentation_reason.clone());
            None
        }
    };
    let displayed: Vec<_> = qualified
        .as_ref()
        .map(|capture| capture.displayed.iter().map(|&(_, time)| time).collect())
        .unwrap_or_default();
    let nav_window = navigation_start.zip(stop).and_then(|(start, stop)| {
        let end = start.checked_add(60 * SECOND)?;
        (stop >= end).then_some((start, end))
    });
    let navigation_pacing = qualified
        .as_ref()
        .and_then(|_| nav_window.and_then(|(start, end)| pacing(&displayed, start, end)));
    let navigation_segments = if scenario == Scenario::B {
        nav_window
            .map(|(start, _)| {
                (0_u32..4)
                    .map(|index| {
                        let seconds = [index * 15, (index + 1) * 15];
                        let t0 = start + u64::from(seconds[0]) * SECOND;
                        let t1 = start + u64::from(seconds[1]) * SECOND;
                        Segment {
                            seconds,
                            submitted_frames: nav_submissions
                                .iter()
                                .filter(|&&time| time >= t0 && time < t1)
                                .count(),
                            presentation: qualified
                                .as_ref()
                                .and_then(|_| pacing(&displayed, t0, t1)),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        vec![]
    };
    let mut full_detail_display_ns = None;
    let mut first_feedback = BTreeMap::new();
    if let Some(capture) = &qualified {
        for &(frame, time) in &capture.displayed {
            if stationary_detail_frames.contains(&frame) {
                full_detail_display_ns =
                    full_detail_display_ns.or(stop.and_then(|stop| time.checked_sub(stop)));
            }
            for input in visible_by_frame.get(&frame).into_iter().flatten().flatten() {
                first_feedback.entry(*input).or_insert(time);
            }
        }
    }
    let mut edited_display_ns = None;
    if !edited_frames.is_empty() && editing.pop().is_some() && edit_ok == Some(true) {
        let revision_trace = inputs_trace(
            input,
            &format!("{scenario:?}-{repetition}-edit-presentation.json"),
            &editing,
            edit_start,
            edit_closing_ns,
        );
        match revision_trace {
            Ok(Some((capture, _))) => {
                edited_display_ns = capture
                    .displayed
                    .into_iter()
                    .find(|(frame, _)| edited_frames.contains(frame))
                    .and_then(|(_, at)| edit_start.and_then(|start| at.checked_sub(start)))
            }
            Ok(None) => {}
            Err(error) => incidents.push(format!("Editing presentation unavailable: {error}")),
        }
    }
    let feedback = |kind| feedback_stats(&inputs, &first_feedback, kind, uncertainty);
    let hover = feedback(Action::Hover);
    let click = feedback(Action::Click);
    let makes_latency = qualified.as_ref().map(|_| {
        hover.total == 60
            && click.total == 30
            && hover.within_100_ms >= 57
            && click.within_100_ms >= 29
            && full_detail_display_ns.is_some_and(|ns| ns.saturating_add(uncertainty) <= SECOND)
    });
    let phases: Vec<_> = PHASES.iter().enumerate().map(|(index, &phase)| {
        let duration_ns = phase_start(phase).and_then(|start| {
            let end = PHASES.get(index + 1).map_or_else(|| entries.last().map(|entry| entry.at_ns), |phase| phase_start(*phase))?;
            end.checked_sub(start)
        });
        let mut memory = None;
        let mut submitted_frames = 0;
        for entry in entries.iter().filter(|entry| entry.phase == phase) {
            if let Event::Frame { tracked_cpu_bytes, tracked_gpu_bytes, resident_cpu_bytes, .. } = entry.data {
                submitted_frames += 1;
                let sample = Memory {
                    tracked_cpu_bytes, tracked_gpu_bytes, resident_cpu_bytes, resident_gpu_bytes: None,
                    unavailable_reason: Some("GPU process residency has no qualified collector in this campaign. CPU values are sampled.".into()),
                };
                let range = memory.get_or_insert_with(|| MemoryRange { first: sample.clone(), peak: sample.clone(), last: sample.clone() });
                range.peak.tracked_cpu_bytes = range.peak.tracked_cpu_bytes.max(tracked_cpu_bytes);
                range.peak.tracked_gpu_bytes = range.peak.tracked_gpu_bytes.max(tracked_gpu_bytes);
                range.peak.resident_cpu_bytes = range.peak.resident_cpu_bytes.max(resident_cpu_bytes);
                range.last = sample;
            }
        }
        PhaseStats { phase, duration_ns, submitted_frames, memory }
    }).collect();
    let runnable = valid_protocol && reference_build && repetition != 0;
    let criteria = vec![
        criterion(
            "SC-003",
            timing_verdict(
                valid_protocol && repetition != 0,
                edit_ok.map(|edit| edit && input_matches == 90),
            ),
            "Source identity at each input and witness selection after edit.",
        ),
        criterion(
            "SC-005",
            timing_verdict(
                runnable,
                navigation_pacing.as_ref().map(Pacing::meets_target),
            ),
            &presentation_reason,
        ),
        criterion(
            "SC-006",
            timing_verdict(runnable, makes_latency),
            &presentation_reason,
        ),
        criterion(
            "SC-007",
            timing_verdict(
                end.is_some() && repetition != 0,
                Some(phases.iter().all(|phase| phase.duration_ns.is_some())),
            ),
            "Phase, memory and incident evidence for the passage.",
        ),
    ];
    PassReport {
        repetition,
        valid_protocol,
        input_total: inputs.len(),
        input_matches,
        visual_candidate_count: candidate_inputs.len(),
        navigation_pacing,
        navigation_segments,
        observed_dropped_frames: qualified.as_ref().map(|capture| capture.dropped),
        hover_latency_p95_ns: qualified.as_ref().and(hover.p95_ns),
        click_latency_p95_ns: qualified.as_ref().and(click.p95_ns),
        hover_within_100_ms: qualified.as_ref().map(|_| hover.within_100_ms),
        click_within_100_ms: qualified.as_ref().map(|_| click.within_100_ms),
        first_full_detail_submission_ns,
        full_detail_display_ns,
        edited_display_ns,
        phases,
        criteria,
        incidents,
    }
}

fn inputs_trace(
    input: &Path,
    file: &str,
    submissions: &[(u64, u64)],
    from: Option<u64>,
    to: Option<u64>,
) -> Result<Option<(Qualified, u64)>> {
    let path = input.join(file);
    let trace: Trace = match File::open(path) {
        Ok(file) => serde_json::from_reader(file)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let raw = Path::new(&trace.raw_capture);
    if !raw
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
        || !input
            .join(raw)
            .metadata()
            .is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
    {
        return Err("Raw presentation evidence is missing from this campaign".into());
    }
    let (from, to) = from.zip(to).ok_or("Pass phase boundaries are incomplete")?;
    let qualified = presentation::validate(&trace, submissions, from, to)?;
    Ok(Some((qualified, trace.clock.max_error_ns)))
}

fn criterion(id: &str, verdict: Verdict, reason: &str) -> Criterion {
    Criterion {
        id: id.into(),
        verdict,
        evidence: vec![],
        reason: reason.into(),
    }
}
