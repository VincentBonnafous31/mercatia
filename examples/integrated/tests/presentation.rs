use mercatia_demo::measurement::presentation::{ClockCorrelation, Display, Trace, validate};

fn trace() -> Trace {
    Trace {
        instrument: "test instrument".into(),
        raw_capture: "test.raw".into(),
        clock: ClockCorrelation {
            method: "test anchors".into(),
            anchors: 3,
            max_error_ns: 500_000,
        },
        lost_events: 0,
        start_ns: 9,
        stop_ns: 50,
        frames: vec![
            Display {
                frame: 1,
                displayed_ns: Some(12),
            },
            Display {
                frame: 2,
                displayed_ns: None,
            },
            Display {
                frame: 3,
                displayed_ns: Some(40),
            },
        ],
    }
}

#[test]
fn dropped_frames_are_explicit_and_never_used_for_intervals() {
    let result = validate(&trace(), &[(1, 10), (2, 20), (3, 30)], 10, 45).unwrap();
    assert_eq!(result.dropped, 1);
    assert_eq!(result.displayed, [(1, 12), (3, 40)]);
}

#[test]
fn lost_events_missing_rows_and_uncorrelated_clocks_refuse_a_verdict() {
    let frames = [(1, 10), (2, 20), (3, 30)];
    let mut invalid = trace();
    invalid.lost_events = 1;
    assert!(validate(&invalid, &frames, 10, 45).is_err());
    invalid.lost_events = 0;
    invalid.clock.anchors = 1;
    assert!(validate(&invalid, &frames, 10, 45).is_err());
    invalid.clock.anchors = 3;
    invalid.clock.max_error_ns = 30_000_000;
    assert!(validate(&invalid, &frames, 10, 45).is_err());
    invalid.clock.max_error_ns = 500_000;
    invalid.frames[1].frame = 3;
    assert!(validate(&invalid, &frames, 10, 45).is_err());
    invalid.frames[1].frame = 2;
    invalid.frames[0].displayed_ns = Some(8);
    assert!(validate(&invalid, &frames, 10, 45).is_err());
}
