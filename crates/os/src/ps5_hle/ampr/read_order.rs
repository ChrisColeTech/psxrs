//! Where APR reads fall and how they ran, for the progress line (`usage.rs` has the counts and
//! times): each read is sequential (it starts where one of its file's recent reads ended),
//! near (within `NEAR` bytes of such an end, either way) or far, which is what decides whether
//! neighbouring reads could be joined or read ahead on a hard disk; and the runs of reads the
//! lanes fetched together (`fetch.rs`), with their wall time.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// "Near": a disk's track, about.
const NEAR: u64 = 1 << 20;
/// Recent read ends kept per file.
const KEPT: usize = 32;

static SEQUENTIAL: AtomicU64 = AtomicU64::new(0);
static NEAR_READS: AtomicU64 = AtomicU64::new(0);
static FAR: AtomicU64 = AtomicU64::new(0);
static RUNS: AtomicU64 = AtomicU64::new(0);
static RUN_READS: AtomicU64 = AtomicU64::new(0);
static RUN_US: AtomicU64 = AtomicU64::new(0);
static ENDS: Mutex<Option<HashMap<u32, Vec<u64>>>> = Mutex::new(None);

/// The reads' places and runs since the last `take`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReadOrder {
    pub sequential: u64,
    pub near: u64,
    pub far: u64,
    pub runs: u64,
    pub run_reads: u64,
    /// The runs' wall time, microseconds.
    pub run_us: u64,
}

impl ReadOrder {
    pub fn take() -> Self {
        let swap = |counter: &AtomicU64| counter.swap(0, Ordering::Relaxed);
        Self {
            sequential: swap(&SEQUENTIAL),
            near: swap(&NEAR_READS),
            far: swap(&FAR),
            runs: swap(&RUNS),
            run_reads: swap(&RUN_READS),
            run_us: swap(&RUN_US),
        }
    }
}

/// A read of `size` bytes of `file` at `offset`, in command order.
pub(super) fn placed(file: u32, offset: u64, size: u64) {
    let mut ends = ENDS.lock().unwrap_or_else(PoisonError::into_inner);
    let ends = ends
        .get_or_insert_with(HashMap::new)
        .entry(file)
        .or_default();
    let counter = if ends.contains(&offset) {
        &SEQUENTIAL
    } else if ends.iter().any(|end| end.abs_diff(offset) < NEAR) {
        &NEAR_READS
    } else {
        &FAR
    };
    counter.fetch_add(1, Ordering::Relaxed);
    if ends.len() == KEPT {
        ends.remove(0);
    }
    ends.push(offset.saturating_add(size));
}

#[cfg(test)]
#[test]
fn reads_are_sequential_near_or_far_by_their_files_recent_ends() {
    let file = 0xfeed_0001;
    placed(file, 0x1000, 0x1000);
    placed(file, 0x2000, 0x800);
    placed(file, 0x9000, 0x100);
    placed(file + 1, 0x2800, 0x10);
    placed(file, 0x40_0000, 0x10);
    ran(3, Duration::from_micros(250));
    let order = ReadOrder::take();
    // 0x1000 and the other file's first are far, 0x2000 follows 0x1000's end, 0x9000 is
    // within 1 MiB of 0x2800, 0x400000 is not.
    assert_eq!((order.sequential, order.near, order.far), (1, 1, 3));
    assert_eq!((order.runs, order.run_reads, order.run_us), (1, 3, 250));
    assert_eq!(ReadOrder::take(), ReadOrder::default());
}

/// The lanes fetched a run of `reads` in `took`.
pub(super) fn ran(reads: usize, took: Duration) {
    RUNS.fetch_add(1, Ordering::Relaxed);
    RUN_READS.fetch_add(reads as u64, Ordering::Relaxed);
    let us = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
    RUN_US.fetch_add(us, Ordering::Relaxed);
}
