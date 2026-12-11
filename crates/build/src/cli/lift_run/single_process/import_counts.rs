//! **Diagnostic, never for play.** With `PSXRS_X5_IMPORT_COUNTS=<seconds>`, the single-process
//! run counts its imports by library, NID and guest thread, and every that many seconds prints
//! the commonest since the last print: what a game that does not move on keeps asking for.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// The most lines one print gives.
const SHOWN: usize = 240;

struct Counts {
    every: Duration,
    since: Instant,
    calls: HashMap<(String, String, u64), u64>,
}

fn counts() -> Option<&'static Mutex<Counts>> {
    static COUNTS: OnceLock<Option<Mutex<Counts>>> = OnceLock::new();
    let made = COUNTS.get_or_init(|| {
        let seconds = std::env::var("PSXRS_X5_IMPORT_COUNTS")
            .ok()?
            .parse::<u64>()
            .ok()?;
        Some(Mutex::new(Counts {
            every: Duration::from_secs(seconds.max(1)),
            since: Instant::now(),
            calls: HashMap::new(),
        }))
    });
    made.as_ref()
}

/// Counts one call, and prints the window's commonest when it has run its length.
pub(super) fn count(library: &str, nid: &str, thread: u64) {
    let Some(counts) = counts() else {
        return;
    };
    let mut counts = counts.lock().unwrap_or_else(PoisonError::into_inner);
    let key = (library.to_owned(), nid.to_owned(), thread);
    *counts.calls.entry(key).or_default() += 1;
    if counts.since.elapsed() < counts.every {
        return;
    }
    let mut calls: Vec<_> = counts.calls.drain().collect();
    calls.sort_by_key(|call| std::cmp::Reverse(call.1));
    let lines: Vec<String> = (calls.iter().take(SHOWN))
        .map(|((library, nid, thread), count)| format!("{count} {library} {nid} t{thread}"))
        .collect();
    eprintln!(
        "import counts ({} kinds): {}",
        calls.len(),
        lines.join("; ")
    );
    counts.since = Instant::now();
}
