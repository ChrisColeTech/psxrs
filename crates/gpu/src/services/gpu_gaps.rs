//! Where the device sat idle between the batches and runs it ran (`PSXRS_DIAG_GPU_GAPS=1`,
//! docs/waves/WAIT-FL.md): each waited submission's first and last timestamp on the device's
//! clock. Laid end to end in an interval, the time between them is the device's idle time, and
//! each gap is named by the reason of the submission that ended it: what the device was
//! waiting for the host to send.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::services::flushes::{Flush, NAMES};

/// Gaps shorter than this are the queue's own handover, not a wait.
const LEAST_GAP_NS: u64 = 100_000;

/// Whether submissions' spans are kept.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_GPU_GAPS").is_ok_and(|it| it == "1"))
}

static SPANS: Mutex<Vec<(Flush, [u64; 2])>> = Mutex::new(Vec::new());

/// The stream's `vkQueueSubmit` calls since the last line.
static SUBMITS: AtomicU64 = AtomicU64::new(0);

/// One `vkQueueSubmit` of the stream's, however many submissions it joins.
pub(crate) fn submitted() {
    SUBMITS.fetch_add(1, Ordering::Relaxed);
}

/// One waited submission's span, ended for `flush`.
pub(crate) fn note(flush: Flush, span: [u64; 2]) {
    let mut spans = SPANS.lock().unwrap_or_else(PoisonError::into_inner);
    spans.push((flush, span));
}

/// The device's busy and idle time over `spans`, and the idle time before each reason's
/// submissions with how many gaps: (busy, idle, each reason's (ns, gaps)).
pub(crate) fn gaps(spans: &mut [(Flush, [u64; 2])]) -> (u64, u64, Vec<(u64, u64)>) {
    spans.sort_by_key(|(_, [start, _])| *start);
    let (mut busy, mut idle, mut before) = (0, 0, vec![(0, 0); NAMES.len()]);
    let mut until: Option<u64> = None;
    for &(flush, [start, end]) in spans.iter() {
        let end = end.max(start);
        match until {
            Some(last) if start > last => {
                let gap = start - last;
                if gap >= LEAST_GAP_NS {
                    idle += gap;
                    before[flush as usize].0 += gap;
                    before[flush as usize].1 += 1;
                }
                busy += end - start;
            }
            Some(last) => busy += end.saturating_sub(last),
            None => busy += end - start,
        }
        until = Some(until.map_or(end, |last| last.max(end)));
    }
    (busy, idle, before)
}

/// The progress line for the spans since the last call; empty when the diagnostic is off.
pub fn gpu_gaps_line() -> String {
    if !on() {
        return String::new();
    }
    let mut spans = std::mem::take(&mut *SPANS.lock().unwrap_or_else(PoisonError::into_inner));
    let count = spans.len();
    let (busy, idle, before) = gaps(&mut spans);
    let ms = |ns: u64| ns as f64 / 1e6;
    let mut each: Vec<_> = NAMES
        .iter()
        .zip(before)
        .filter(|(_, (ns, _))| *ns > 0)
        .collect();
    each.sort_by_key(|(_, (ns, _))| std::cmp::Reverse(*ns));
    let each: Vec<String> = each
        .iter()
        .map(|(name, (ns, n))| format!("{name} {:.1} ms ({n})", ms(*ns)))
        .collect();
    let submits = SUBMITS.swap(0, Ordering::Relaxed);
    format!(
        "lift progress gpu gaps: {count} submissions in {submits} queue submits, busy {:.1} \
         ms, idle {:.1} ms; idle before: {}\n",
        ms(busy),
        ms(idle),
        each.join(", ")
    )
}

#[cfg(test)]
#[path = "tests/gpu_gaps.rs"]
mod tests;
