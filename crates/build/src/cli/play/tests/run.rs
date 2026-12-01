use std::path::Path;

use super::details;

/// A normal run's text.
fn stop_text(success: bool, output: &str) -> String {
    super::stop_text(success, output, &details(None))
}

#[test]
fn a_test_run_names_its_own_log() {
    let log = Path::new("D:\\runs\\1").join("lift-run.log");
    let text = super::stop_text(true, "", &details(Some(&log)));
    let wanted = format!("The run's output is in {}.", log.display());
    assert!(text.ends_with(&wanted), "{text}");
    let text = super::stop_text(false, "psxrs-build: a reason\n", &details(Some(&log)));
    assert!(
        text.ends_with(&wanted) && !text.contains("beside"),
        "{text}"
    );
}

#[test]
fn an_unimplemented_function_is_named_with_or_without_its_detail() {
    // lift-run's line as a real run printed it (Burst Re:Newal through the launcher, X10)
    let output = "lift import: ...\npsxrs-build: lift guest stopped at Unimplemented \
                  libSceNgs2:pgFAiLR5qT4:sceNgs2SystemQueryBufferSize: no sourced \
                  implementation\n";
    let text = stop_text(false, output);
    assert!(
        text.starts_with("Stopped at sceNgs2SystemQueryBufferSize: "),
        "{text}"
    );
    let bare = "psxrs-build: lift guest stopped at Unimplemented \
                libSceNgs2:pgFAiLR5qT4:sceNgs2SystemQueryBufferSize\n";
    let text = stop_text(false, bare);
    assert!(
        text.starts_with("Stopped at sceNgs2SystemQueryBufferSize: "),
        "{text}"
    );
    assert!(text.ends_with("lift-run.log beside the game."), "{text}");
}

#[test]
fn a_stop_in_the_gpu_carries_its_reason() {
    let output = "psxrs-build: lift guest stopped at gpu shader: program 0x1234abcd: \
                  s_swappc_b64 has no translation\n";
    let text = stop_text(false, output);
    assert!(
        text.starts_with("Stopped: lift guest stopped at gpu shader: program 0x1234abcd"),
        "{text}"
    );
}

#[test]
fn another_unimplemented_function_is_named() {
    let output = "psxrs-build: lift guest stopped at Unimplemented libkernel:pB-yGZ2nQ9o:\
                  sceKernelSomething\r\n";
    let text = stop_text(false, output);
    assert!(text.starts_with("Stopped at sceKernelSomething: psxrs does not implement it yet."));
}

#[test]
fn other_stops_carry_lift_runs_reason_and_a_clean_end_says_so() {
    let text = stop_text(
        false,
        "psxrs-build: lift-image exited exit code: 3: DONE 1 0\n",
    );
    assert!(
        text.starts_with("Stopped: lift-image exited exit code: 3"),
        "{text}"
    );
    let silent = stop_text(false, "");
    assert!(silent.contains("without a reason"), "{silent}");
    assert!(stop_text(true, "").starts_with("The run ended without a stop."));
}
