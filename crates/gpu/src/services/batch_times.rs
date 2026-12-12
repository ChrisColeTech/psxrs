//! How long batches of recorded draws took, for each reason they ended, since they were last
//! taken: the GPU's own time between the first and last command (timestamp queries), and how
//! long the CPU blocked on its fence, including deferred-label dependencies before retirement. A batch
//! whose submit failed counts in neither.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::services::flushes::{Flush, NAMES};

/// One submit's times. `gpu` is `None` when the device didn't measure it: its queue family
/// has no valid timestamp bits, or the timestamps couldn't be read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Timing {
    pub gpu: Option<Duration>,
    pub waited: Duration,
    /// Where it began and ended on the device's clock, with `PSXRS_DIAG_GPU_GAPS=1`.
    pub span: Option<[u64; 2]>,
}

/// One reason's batches, how many of them the GPU measured, its time for those, and the
/// CPU's wait for all of them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BatchTimes {
    pub reason: &'static str,
    pub batches: u64,
    pub measured: u64,
    pub gpu: Duration,
    pub waited: Duration,
}

/// Batches, measured batches, GPU nanoseconds and waited nanoseconds, for each reason.
struct Totals([[AtomicU64; 4]; NAMES.len()]);

impl Totals {
    const fn new() -> Self {
        Self([const { [const { AtomicU64::new(0) }; 4] }; NAMES.len()])
    }

    fn add(&self, flush: Flush, timing: Timing) {
        let [batches, measured, gpu, waited] = &self.0[flush as usize];
        batches.fetch_add(1, Ordering::Relaxed);
        if let Some(time) = timing.gpu {
            measured.fetch_add(1, Ordering::Relaxed);
            gpu.fetch_add(time.as_nanos() as u64, Ordering::Relaxed);
        }
        waited.fetch_add(timing.waited.as_nanos() as u64, Ordering::Relaxed);
    }

    fn take(&self) -> Vec<BatchTimes> {
        let take = |row: &[AtomicU64; 4]| row.each_ref().map(|it| it.swap(0, Ordering::Relaxed));
        let each = NAMES.iter().zip(&self.0);
        let each = each.map(|(reason, row)| {
            let [batches, measured, gpu, waited] = take(row);
            BatchTimes {
                reason,
                batches,
                measured,
                gpu: Duration::from_nanos(gpu),
                waited: Duration::from_nanos(waited),
            }
        });
        each.collect()
    }
}

static TOTALS: Totals = Totals::new();

/// Counts one batch that ended for this reason, with its submit's times.
pub(crate) fn add(flush: Flush, timing: Timing) {
    if let Some(span) = timing.span {
        crate::services::gpu_gaps::note(flush, span);
    }
    TOTALS.add(flush, timing);
}

/// Each reason's batch times since the last call, in the order of `take_flushes`.
pub fn take_batch_times() -> Vec<BatchTimes> {
    TOTALS.take()
}

#[cfg(test)]
#[path = "tests/batch_times.rs"]
mod tests;
