//! A run the host ended (docs/waves/FLWIN.md R2.5, A2). When the window closes, the host stops
//! the session's lifecycle (`graphics/close_stop.rs`): main's pending call to the host fails,
//! the runner's `lx_ending` marks it halted, and main says `DONE 1 ...` and exits 1, the same
//! line and code as a guest that stopped on its own. Such an end is clean when the host had
//! begun its stop before the `DONE` came and main stopped at no unsupported instruction.

/// Whether `done`, read with the image's failing exit status, is the end of a run the host
/// stopped (`stopped`: the lifecycle stop had run when the line was read).
pub(super) fn host_stopped(done: &str, stopped: bool, code: Option<i32>) -> bool {
    let fields: Vec<&str> = done.split_whitespace().collect();
    // A crash after DONE, unsupported class, or partial report is not cancellation.
    stopped
        && code == Some(1)
        && matches!(
            fields.as_slice(),
            ["DONE", "1", "0", "0", "0", "0", "0", rip, source, kind]
                if u64::from_str_radix(rip, 16).is_ok()
                    && u64::from_str_radix(source, 16).is_ok()
                    && kind.parse::<u32>().is_ok()
        )
}

#[cfg(test)]
#[path = "tests/stop_end.rs"]
mod tests;
