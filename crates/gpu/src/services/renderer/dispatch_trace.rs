//! **Diagnostic, never for play.** With `PSXRS_DIAG_DRAW_TRACE`, a compute dispatch prints a
//! line of its own: its program, its groups, and the number of the last draw queued before
//! it. The draw trace's own lines are printed by the recorder's thread, later than the
//! interpreter meets a dispatch, so the number is what places a dispatch among the draws.

use std::sync::atomic::{AtomicU64, Ordering};

use super::draw_trace::traced;

static QUEUED: AtomicU64 = AtomicU64::new(0);

/// A draw is about to be queued for the recorder: it takes the trace's next number there.
pub(super) fn drew() {
    QUEUED.fetch_add(1, Ordering::Relaxed);
}

/// A dispatch of `groups` of the program `hash` is about to run.
pub(super) fn dispatched(hash: u64, groups: [u32; 3]) {
    if traced() {
        let after = QUEUED.load(Ordering::Relaxed);
        eprintln!("draw trace dispatch {hash:016x} groups {groups:?} after draw {after}");
    }
}
