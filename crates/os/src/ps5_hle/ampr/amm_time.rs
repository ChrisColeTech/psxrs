//! How long the AMM engine's mapping commands took to run, for the progress line: an unmap
//! first waits for the GPU work queued before it (`GuestMapper`), so a slow GPU queue shows here
//! as slow AMM commands, and the APR waits on the counters written after them.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// The mapping commands run since the last `take`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AmmTime {
    pub commands: u64,
    pub us: u64,
    /// The longest: its microseconds and its kind.
    pub longest: Option<(u64, String)>,
}

static TIME: Mutex<Option<AmmTime>> = Mutex::new(None);

/// Runs a mapping command of `kind` and notes how long it took.
pub(super) fn timed<T>(kind: impl std::fmt::Debug, run: impl FnOnce() -> T) -> T {
    let start = std::time::Instant::now();
    let done = run();
    ran(kind, start.elapsed());
    done
}

/// A mapping command of `kind` ran for `took`.
fn ran(kind: impl std::fmt::Debug, took: Duration) {
    let us = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
    let mut time = TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let time = time.get_or_insert_with(AmmTime::default);
    time.commands += 1;
    time.us = time.us.saturating_add(us);
    if time.longest.as_ref().is_none_or(|(most, _)| *most < us) {
        time.longest = Some((us, format!("{kind:?}")));
    }
}

pub(super) fn take() -> AmmTime {
    let mut time = TIME.lock().unwrap_or_else(PoisonError::into_inner);
    time.take().unwrap_or_default()
}

#[cfg(test)]
#[path = "tests/amm_time.rs"]
mod tests;
