//! **Diagnostic, never for play.** With `PSXRS_DIAG_RETIRES=1`, each retirement of the wave
//! stream's runs (`wave_stream_retire.rs`) is counted by its cause, and the counts are printed
//! every 500 retirements (docs/waves/L1-GFX7.md §7). A caller names its cause with `because`
//! just before it retires; a retirement with none named counts as `settle`. A host access that
//! waits names what in the runs reached it with `detail` (`wave_flight.rs`, FLWIN-REF R2), and
//! names its cause only when its caller named none (`because_unless_named`).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

const SETTLE: &str = "settle";
const EVERY: u64 = 500;

thread_local! {
    static CAUSE: Cell<&'static str> = const { Cell::new(SETTLE) };
    static DETAIL: Cell<Option<&'static str>> = const { Cell::new(None) };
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

/// Names the cause unless the caller already named one.
pub(super) fn because_unless_named(cause: &'static str) {
    if wanted() && CAUSE.with(Cell::get) == SETTLE {
        CAUSE.with(|it| it.set(cause));
    }
}

/// Names what made the retirement this thread makes next necessary.
pub(super) fn detail(what: &'static str) {
    if wanted() {
        DETAIL.with(|it| it.set(Some(what)));
    }
}

/// The most host writes logged with the stored span that reached them.
const LOGGED: u64 = 40;

/// Logs a host write at `address` that a run's stored span reached, the first `LOGGED` times.
pub(super) fn reached(address: u64, span: Option<(u64, u64)>) {
    static SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let Some((from, bytes)) = span.filter(|_| wanted()) else {
        return;
    };
    let cause = CAUSE.with(Cell::get);
    if SEEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < LOGGED {
        eprintln!("diag retires: {cause} at {address:#x} in a stored span {from:#x} + {bytes:#x}");
    }
}

/// The key a retirement is counted under: its cause, and what made it necessary.
fn key(cause: &'static str, detail: Option<&'static str>) -> String {
    match detail {
        Some(detail) => format!("{cause}: {detail}"),
        None => cause.to_owned(),
    }
}

/// Counts a retirement (`retired` says whether any run was waited for) under the cause named.
pub(super) fn count(retired: bool) {
    if !wanted() {
        return;
    }
    let cause = CAUSE.with(|it| it.replace(SETTLE));
    let detail = DETAIL.with(|it| it.replace(None));
    if !retired {
        return;
    }
    static COUNTS: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());
    let mut counts = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    *counts.entry(key(cause, detail)).or_default() += 1;
    if counts.values().sum::<u64>().is_multiple_of(EVERY) {
        eprintln!("diag retires by cause: {counts:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::key;

    #[test]
    fn a_retirement_is_counted_by_its_cause_and_what_reached_it() {
        assert_eq!(key("settle", None), "settle");
        assert_eq!(
            key("label landing", Some("a run reads it")),
            "label landing: a run reads it"
        );
    }
}
