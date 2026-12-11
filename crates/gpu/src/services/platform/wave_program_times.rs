//! **Diagnostic, never for play.** With `PSXRS_DIAG_DISPATCH_TIMES=1`, every dispatch the wave
//! runner records is waited for alone, and the device's time for it is added up by its
//! program and the groups it ran over; the twelve programs with the most time are printed
//! every 2,000 dispatches. It names the programs a frame's compute time goes to.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

const EVERY: u64 = 2000;
const SHOWN: usize = 12;

pub(super) fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_DISPATCH_TIMES").is_ok_and(|it| it == "1"))
}

/// One program's dispatches over the same groups: how many, and the device's time.
type Totals = HashMap<(&'static str, u64, [u32; 3]), (u64, Duration)>;

/// Adds one dispatch's time: `kind` says which model ran it, `key` names its program.
pub(super) fn add(kind: &'static str, key: u64, groups: [u32; 3], gpu: Option<Duration>) {
    let (true, Some(gpu)) = (wanted(), gpu) else {
        return;
    };
    static TOTALS: Mutex<Option<(u64, Totals)>> = Mutex::new(None);
    let mut held = TOTALS.lock().unwrap_or_else(PoisonError::into_inner);
    let (count, totals) = held.get_or_insert_with(Default::default);
    let entry = totals.entry((kind, key, groups)).or_default();
    *entry = (entry.0 + 1, entry.1 + gpu);
    *count += 1;
    if !count.is_multiple_of(EVERY) {
        return;
    }
    let mut most: Vec<_> = totals.drain().collect();
    most.sort_by_key(|(_, (_, time))| std::cmp::Reverse(*time));
    let all: Duration = most.iter().map(|(_, (_, time))| *time).sum();
    eprintln!("diag dispatch times: {EVERY} dispatches, {all:?}");
    for ((kind, key, groups), (runs, time)) in most.into_iter().take(SHOWN) {
        eprintln!("diag dispatch times: {kind} {key:016x} groups {groups:?}: {runs} in {time:?}");
    }
}
