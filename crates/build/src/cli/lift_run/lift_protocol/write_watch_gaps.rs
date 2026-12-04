//! Opt-in (`PSXRS_WATCH_GAPS`): the lengths of the ranges the GPU looks at and the gaps between
//! one look and the next, in pages, printed every `EVERY` looks: the data that chooses
//! `WATCH_MERGE_GAP_PAGES` (S7c-1). Consecutive looks are mostly one draw's; the counts say
//! how often a shared report would help, not that it may be used across draws.

use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

const EVERY: u64 = 200_000;
/// Bucket upper bounds, in pages; the last bucket is everything above.
const BOUNDS: [u64; 8] = [0, 1, 4, 16, 32, 64, 256, 1024];

static ON: LazyLock<bool> = LazyLock::new(|| std::env::var_os("PSXRS_WATCH_GAPS").is_some());
static SPANS: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];
static GAPS: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];
static LOOKS: AtomicU64 = AtomicU64::new(0);
static LAST: Mutex<Option<RangeInclusive<u64>>> = Mutex::new(None);

fn bucket(value: u64) -> usize {
    BOUNDS
        .iter()
        .position(|bound| value <= *bound)
        .unwrap_or(BOUNDS.len())
}

/// Counts one look at `pages`.
pub(super) fn look(pages: &RangeInclusive<u64>) {
    if !*ON {
        return;
    }
    SPANS[bucket(pages.end() - pages.start() + 1)].fetch_add(1, Ordering::Relaxed);
    let previous = LAST
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(pages.clone());
    if let Some(previous) = previous {
        let gap = if pages.start() > previous.end() {
            pages.start() - previous.end() - 1
        } else if previous.start() > pages.end() {
            previous.start() - pages.end() - 1
        } else {
            0
        };
        GAPS[bucket(gap)].fetch_add(1, Ordering::Relaxed);
    }
    if LOOKS.fetch_add(1, Ordering::Relaxed) % EVERY == EVERY - 1 {
        let counts = |all: &[AtomicU64; 9]| -> Vec<u64> {
            all.iter()
                .map(|count| count.load(Ordering::Relaxed))
                .collect()
        };
        eprintln!(
            "watch gaps: buckets <= {BOUNDS:?} pages, then more; spans {:?}; gaps to the previous look {:?}",
            counts(&SPANS),
            counts(&GAPS)
        );
    }
}
