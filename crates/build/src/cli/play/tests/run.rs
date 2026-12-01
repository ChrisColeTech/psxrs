use super::stop_text;

#[test]
fn the_gpu_boundary_is_said_as_the_run_state_not_a_crash() {
    // lift-run's line as a real run printed it (Burst Re:Newal through the launcher, X10)
    let output = "lift import: ...\npsxrs-build: lift guest stopped at Unimplemented \
                  libSceVideoOut:Up36PTk687E:sceVideoOutOpen: no sourced implementation\n";
    let text = stop_text(false, output);
    assert!(text.starts_with("Stopped at sceVideoOutOpen: "), "{text}");
    let bare = "psxrs-build: lift guest stopped at Unimplemented \
                libSceVideoOut:Up36PTk687E:sceVideoOutOpen\n";
    let text = stop_text(false, bare);
    assert!(text.starts_with("Stopped at sceVideoOutOpen: "), "{text}");
    assert!(
        text.contains("no graphics yet") && text.contains("not a crash"),
        "{text}"
    );
    assert!(text.ends_with("lift-run.log beside the game."), "{text}");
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
