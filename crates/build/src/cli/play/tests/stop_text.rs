use std::path::Path;

use super::details;

fn stop_text(success: bool, output: &str) -> String {
    super::stop_text(
        success,
        output,
        &details(Path::new("D:\\game\\lift-run.log")),
    )
}

#[test]
fn every_stop_names_its_log_by_its_path() {
    let wanted = "The run's output is in D:\\game\\lift-run.log.";
    for text in [
        stop_text(true, ""),
        stop_text(false, "psxrs-build: a reason\n"),
        stop_text(false, ""),
    ] {
        assert!(text.ends_with(wanted), "{text}");
    }
}

#[test]
fn an_unimplemented_function_is_named_with_all_of_its_reason() {
    // lift-run's line as a real run printed it (Burst Re:Newal through the launcher, X10)
    let output = "lift import: ...\npsxrs-build: lift guest stopped at Unimplemented \
                  libSceNgs2:pgFAiLR5qT4:sceNgs2SystemQueryBufferSize: no sourced \
                  implementation\n";
    let text = stop_text(false, output);
    assert!(
        text.starts_with(
            "Stopped at sceNgs2SystemQueryBufferSize: psxrs does not implement it yet. \
             (libSceNgs2:pgFAiLR5qT4:sceNgs2SystemQueryBufferSize: no sourced implementation)"
        ),
        "{text}"
    );
    let bare = "psxrs-build: lift guest stopped at Unimplemented \
                libSceNgs2:pgFAiLR5qT4:sceNgs2SystemQueryBufferSize\n";
    let text = stop_text(false, bare);
    assert!(
        text.starts_with("Stopped at sceNgs2SystemQueryBufferSize: "),
        "{text}"
    );
}

#[test]
fn a_stop_in_the_gpu_carries_its_reason() {
    let output = "psxrs-build: lift guest stopped at gpu shader: program 0x1234abcd: \
                  s_swappc_b64 has no translation\n";
    let text = stop_text(false, output);
    assert!(
        text.starts_with(
            "Stopped: lift guest stopped at gpu shader: program 0x1234abcd: s_swappc_b64 has no \
             translation"
        ),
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
