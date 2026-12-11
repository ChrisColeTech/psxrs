//! **Diagnostic, never for play.** With `PSXRS_DIAG_RETIRES=1`, each retirement of the wave
//! stream's runs (`wave_stream_retire.rs`) is counted by its cause, and the counts are printed
//! every 500 retirements (docs/waves/L1-GFX7.md §7). A caller names its cause with `because`
//! just before it retires; a retirement with none named counts as `settle`.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

const SETTLE: &str = "settle";
const EVERY: u64 = 500;

thread_local! {
    static CAUSE: Cell<&'static str> = const { Cell::new(SETTLE) };
}

fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_RETIRES").is_ok_and(|it| it == "1"))
}

/// Names the cause of the retirement this thread makes next.
pub(crate) fn because(cause: &'static str) {
    if wanted() {
        CAUSE.with(|it| it.set(cause));
    }
}

/// Counts a retirement (`retired` says whether any run was waited for) under the cause named.
pub(super) fn count(retired: bool) {
    if !wanted() {
        return;
    }
    let cause = CAUSE.with(|it| it.replace(SETTLE));
    if !retired {
        return;
    }
    static COUNTS: Mutex<BTreeMap<&'static str, u64>> = Mutex::new(BTreeMap::new());
    let mut counts = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    *counts.entry(cause).or_default() += 1;
    if counts.values().sum::<u64>().is_multiple_of(EVERY) {
        eprintln!("diag retires by cause: {counts:?}");
    }
}
