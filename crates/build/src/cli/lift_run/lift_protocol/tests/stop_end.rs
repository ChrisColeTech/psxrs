use super::host_stopped;

/// The line p1 ended with (docs/waves/FLWIN.md R2.5, A2): main halted by its failed call.
const STOPPED: &str = "DONE 1 0 0 0 0 0 7fff000000000048 140a6a6a0 3\n";

#[test]
fn a_halt_after_the_hosts_stop_is_a_clean_end() {
    assert!(host_stopped(STOPPED, true));
}

#[test]
fn the_same_halt_without_a_stop_is_still_a_fault() {
    assert!(!host_stopped(STOPPED, false));
}

#[test]
fn an_unsupported_instruction_is_a_fault_even_after_a_stop() {
    let unsupported = "DONE 1 0 0 0 140a6a6a0 7 140a6a6a0 0 0";
    assert!(!host_stopped(unsupported, true));
}

#[test]
fn other_halts_and_other_lines_are_not_stops() {
    assert!(!host_stopped("DONE 0 0 0 0 0 0 0 0 0", true));
    assert!(!host_stopped("DONE 2 1 0 0 0 0 0 0 0", true));
    assert!(!host_stopped("RES 1 ERROR", true));
    assert!(!host_stopped("", true));
}
