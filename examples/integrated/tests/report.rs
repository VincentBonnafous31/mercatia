use mercatia_demo::{
    measurement::schema::{Counts, Verdict},
    report::{pacing, timing_verdict},
};

#[test]
fn timing_cannot_pass_without_complete_qualified_evidence() {
    assert_eq!(timing_verdict(false, Some(true)), Verdict::Unmeasured);
    assert_eq!(timing_verdict(true, None), Verdict::Unmeasured);
    assert_eq!(timing_verdict(true, Some(false)), Verdict::Failed);
    assert_eq!(timing_verdict(true, Some(true)), Verdict::Passed);
}

#[test]
fn pacing_uses_the_full_window_and_consecutive_display_times() {
    let display = [10_000_000, 20_000_000, 50_000_000];
    let stats = pacing(&display, 0, 60_000_000).unwrap();
    assert_eq!(stats.frames, 3);
    assert_eq!(stats.mean_fps, 50.0);
    assert_eq!(stats.median_ns, Some(10_000_000));
    assert_eq!(stats.p95_ns, Some(30_000_000));
    assert!(!stats.meets_target());
    assert!(pacing(&[50, 20], 0, 60).is_none());
}

#[test]
fn older_count_records_keep_their_submitted_vertex_count() {
    let counts: Counts = serde_json::from_str(
        r#"{"source_zones":5000,"source_quads":50000,"source_vertices":1000000,
            "visible_zones":100,"visible_quads":1000,"displayed_vertices":300}"#,
    )
    .unwrap();
    assert_eq!(counts.submitted_vertices, 300);
    let record = serde_json::to_value(counts).unwrap();
    assert_eq!(record["submitted_vertices"], 300);
    assert!(record.get("displayed_vertices").is_none());
}
