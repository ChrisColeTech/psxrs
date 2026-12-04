//! Where a window present's time goes (docs/09 P07 row: the acquire/copy/queue-present split),
//! counted apart from the phases so the `present` phase keeps its meaning. For each part:
//! how many, the total, the longest, and how many took over a millisecond (the spikes a mean
//! hides). For a developer's progress line.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The parts of `Swapchain::present`, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Part {
    /// `vkAcquireNextImageKHR`.
    Acquire,
    /// Waiting on the CPU for an acquire fence before reusing it: this acquire's own, right
    /// after it (until the deferral), or the previous acquire's, before this one.
    AcquireWait,
    /// Waiting on the CPU for a render-finished semaphore's earlier present to let it go.
    ImageWait,
    /// The one submission (retained image fill, clear and blit) and its fence wait.
    Submit,
    /// `vkQueuePresentKHR`.
    Queue,
}

const NAMES: [&str; 5] = [
    "acquire",
    "acquire wait",
    "image wait",
    "submit",
    "queue present",
];
const SPIKE: Duration = Duration::from_millis(1);

/// Count, nanoseconds, longest nanoseconds and spikes, by part.
static TOTALS: [[AtomicU64; 4]; NAMES.len()] =
    [const { [const { AtomicU64::new(0) }; 4] }; NAMES.len()];

/// Does `work` and counts its time under `part`.
pub(crate) fn timed<T>(part: Part, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = work();
    add(part, start.elapsed());
    result
}

fn add(part: Part, took: Duration) {
    let [count, total, longest, spikes] = &TOTALS[part as usize];
    let nanoseconds = took.as_nanos() as u64;
    count.fetch_add(1, Ordering::Relaxed);
    total.fetch_add(nanoseconds, Ordering::Relaxed);
    longest.fetch_max(nanoseconds, Ordering::Relaxed);
    if took > SPIKE {
        spikes.fetch_add(1, Ordering::Relaxed);
    }
}

/// The progress line since the last call, or nothing when no window present happened.
pub fn present_split_line() -> String {
    let taken = TOTALS
        .each_ref()
        .map(|part| part.each_ref().map(|it| it.swap(0, Ordering::Relaxed)));
    line(&taken)
}

fn line(taken: &[[u64; 4]; NAMES.len()]) -> String {
    if taken.iter().all(|[count, ..]| *count == 0) {
        return String::new();
    }
    let milliseconds = |nanoseconds: u64| nanoseconds as f64 / 1e6;
    let each = NAMES
        .iter()
        .zip(taken)
        .map(|(name, [count, total, longest, spikes])| {
            format!(
                "{count} {name} {:.1} ms (longest {:.2}, {spikes} over 1 ms)",
                milliseconds(*total),
                milliseconds(*longest)
            )
        });
    format!(
        "lift progress present split: {}\n",
        each.collect::<Vec<_>>().join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_every_part_with_its_spikes_and_none_before_a_present() {
        assert_eq!(line(&[[0; 4]; 5]), "");
        let mut taken = [[0; 4]; 5];
        taken[Part::ImageWait as usize] = [3, 4_500_000, 3_000_000, 2];
        let text = line(&taken);
        assert!(
            text.contains("3 image wait 4.5 ms (longest 3.00, 2 over 1 ms)"),
            "{text}"
        );
        assert!(
            text.starts_with("lift progress present split: 0 acquire 0.0 ms"),
            "{text}"
        );
    }
}
