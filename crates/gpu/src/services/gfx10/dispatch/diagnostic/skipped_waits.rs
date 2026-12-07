//! **Diagnostic skip, never for play** (`diagnostic.rs`, `PSXRS_DIAG_SKIP_REFUSED_DISPATCHES`).
//! Once a draw or dispatch has been skipped, a `WAIT_REG_MEM` whose label that work would have
//! written never comes true: the wait is given `SHORT_LIMIT` (a label another queue writes still
//! has that long), and one that still isn't met is logged as `CONSEQUENCE` and goes on, as the
//! target-memory reads of a skipped draw do. An address that was given up once is not waited for
//! again (its later meetings are logged at 2, 4, 8 ...). Nothing here applies without a skip.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use crate::model::Error;

/// Set by the diagnostic when it has skipped a command.
pub(super) static SKIPPED_ANY: AtomicBool = AtomicBool::new(false);
/// How long a wait is given after a skip.
const SHORT_LIMIT: Duration = Duration::from_secs(1);
/// What a wait that ran out says.
const TIMED_OUT: &str = "was not met in";

/// Each given-up label and how often its wait was met.
fn given_up() -> &'static Mutex<HashMap<u64, u64>> {
    static GIVEN_UP: OnceLock<Mutex<HashMap<u64, u64>>> = OnceLock::new();
    GIVEN_UP.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The time the wait on `address` is given, `normal` unless a skip has happened.
pub(in crate::services::gfx10) fn limit(address: u64, normal: Duration) -> Duration {
    if !SKIPPED_ANY.load(Ordering::Relaxed) {
        return normal;
    }
    match given_up().lock().map(|it| it.contains_key(&address)) {
        Ok(true) => Duration::ZERO,
        _ => SHORT_LIMIT,
    }
}

/// The wait's result: a time-out after a skip is a consequence of it, logged and passed.
pub(in crate::services::gfx10) fn forgiven(
    address: u64,
    result: Result<(), Error>,
) -> Result<(), Error> {
    let Err(error) = &result else { return result };
    if !SKIPPED_ANY.load(Ordering::Relaxed) || !error.to_string().contains(TIMED_OUT) {
        return result;
    }
    let Ok(mut given_up) = given_up().lock() else {
        return result;
    };
    let met = given_up.entry(address).or_insert(0);
    *met += 1;
    if met.is_power_of_two() {
        eprintln!(
            "gfx10 wait on {address:#x}: CONSEQUENCE (diagnostic, not waited for) met {met} \
             times: {error}"
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/skipped_waits.rs"]
mod tests;
