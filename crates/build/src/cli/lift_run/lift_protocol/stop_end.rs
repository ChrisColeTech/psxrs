//! A run the host ended (docs/waves/FLWIN.md R2.5, A2). When the window closes, the host stops
//! the session's lifecycle (`graphics/close_stop.rs`): main's pending call to the host fails,
//! the runner's `lx_ending` marks it halted, and main says `DONE 1 ...` and exits 1, the same
//! line and code as a guest that stopped on its own. Such an end is clean when the host had
//! begun its stop before the `DONE` came and main stopped at no unsupported instruction.

/// The `DONE` fields: halted, boundary hit, boundary address, boundary callsite, unsupported
/// address, class, rip, dispatch source, dispatch kind.
const HALTED: usize = 1;
const UNSUPPORTED: usize = 5;

/// Whether `done`, read with the image's failing exit status, is the end of a run the host
/// stopped (`stopped`: the lifecycle stop had run when the line was read).
pub(super) fn host_stopped(done: &str, stopped: bool) -> bool {
    let fields: Vec<&str> = done.split_whitespace().collect();
    let halted = fields.get(HALTED).copied();
    let unsupported = fields.get(UNSUPPORTED).copied();
    stopped && fields.first() == Some(&"DONE") && halted == Some("1") && unsupported == Some("0")
}

#[cfg(test)]
#[path = "tests/stop_end.rs"]
mod tests;
