//! **Diagnostic, never for play.** With `PSXRS_DIAG_PASSES=1`, each draw is counted by whether
//! it continued the open render pass (`pass.rs`) or why it began one, and the counts are
//! printed every 20,000 draws. A tile GPU loads and stores every attachment at each pass, so
//! what begins passes is what the device's time goes to.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

const EVERY: u64 = 20_000;

fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_PASSES").is_ok_and(|it| it == "1"))
}

/// Counts a draw under `cause`: why it began a pass, or that it continued one.
pub(in crate::services::platform::render) fn count(cause: impl FnOnce() -> &'static str) {
    if !wanted() {
        return;
    }
    static COUNTS: Mutex<BTreeMap<&'static str, u64>> = Mutex::new(BTreeMap::new());
    let mut counts = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    *counts.entry(cause()).or_default() += 1;
    if counts.values().sum::<u64>().is_multiple_of(EVERY) {
        eprintln!("diag passes by cause: {counts:?}");
    }
}
