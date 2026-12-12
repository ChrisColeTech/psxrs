use std::time::Duration;

use super::{BatchTimes, Timing, Totals};
use crate::services::flushes::{Flush, NAMES};

/// Each reason has its own times, in the order of the flush names. An unmeasured GPU time
/// counts the batch and its wait, not a GPU time of 0. They are taken once.
#[test]
fn batch_times_are_counted_by_reason_and_taken_once() {
    let totals = Totals::new();
    let ms = Duration::from_millis;
    let timing = |gpu: Option<u64>, waited| Timing {
        gpu: gpu.map(ms),
        waited: ms(waited),
        span: None,
    };
    totals.add(Flush::EndOfPipe, timing(Some(3), 4));
    totals.add(Flush::EndOfPipe, timing(Some(5), 7));
    totals.add(Flush::Full, timing(None, 9));
    totals.add(Flush::Full, timing(Some(2), 2));
    let taken = totals.take();
    assert_eq!(taken.len(), NAMES.len());
    let reasons: Vec<_> = taken.iter().map(|times| times.reason).collect();
    assert_eq!(reasons, NAMES);
    let end_of_pipe = BatchTimes {
        reason: "end of pipe",
        batches: 2,
        measured: 2,
        gpu: ms(8),
        waited: ms(11),
    };
    let full = BatchTimes {
        reason: "full",
        batches: 2,
        measured: 1,
        gpu: ms(2),
        waited: ms(11),
    };
    assert_eq!(taken[Flush::EndOfPipe as usize], end_of_pipe);
    assert_eq!(taken[Flush::Full as usize], full);
    let others = taken.iter().filter(|times| times.batches == 0);
    assert_eq!(others.count(), NAMES.len() - 2);
    let again = totals.take();
    let empty = |times: &BatchTimes| {
        BatchTimes {
            reason: times.reason,
            ..BatchTimes::default()
        } == *times
    };
    assert!(again.iter().all(empty));
}
