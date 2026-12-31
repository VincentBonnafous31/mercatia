use std::process::Command;

#[test]
fn experimental_render_modes_reach_normal_argument_validation() {
    for mode in ["geometry", "textures", "hybrid"] {
        let output = Command::new(env!("CARGO_BIN_EXE_mercatia-demo"))
            .args(["run", "--render-mode", mode])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains("missing --data"), "{mode}: {error}");
    }
}

#[test]
fn baseline_render_mode_reaches_normal_argument_validation() {
    for options in [vec![], vec!["--render-mode", "s5"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_mercatia-demo"))
            .arg("run")
            .args(options)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("missing --data"));
    }
}

#[test]
fn unknown_render_mode_is_rejected() {
    let output = Command::new(env!("CARGO_BIN_EXE_mercatia-demo"))
        .args(["run", "--render-mode", "prototype"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown render mode"));
}

#[test]
fn repeated_render_mode_cannot_change_or_hide_the_requested_mode() {
    let output = Command::new(env!("CARGO_BIN_EXE_mercatia-demo"))
        .args(["run", "--render-mode", "s5", "--render-mode", "hybrid"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("only once"));
}
