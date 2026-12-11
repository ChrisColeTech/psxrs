//! Inclusive wall times at draw preparation and its synchronization boundaries.
//! These overlap (prepare contains bindings; hazard retirement may be inside either).
//! They are not CPU times and must not be added across threads or nested boundaries.
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::Span;

#[derive(Clone, Copy)]
pub(crate) enum Part {
    Prepare,
    FirstPass,
    Indices,
    Streams,
    Bindings,
    Tail,
    RecorderQueue,
    RecorderAhead,
    RecorderDrain,
    RecorderLock,
    HazardLock,
    HazardRetire,
    ComputeTexels,
    ComputeTargetParts,
}

const NAMES: [&str; 14] = [
    "prepare",
    "first-pass",
    "indices",
    "streams",
    "bindings",
    "tail",
    "recorder-queue",
    "recorder-ahead",
    "recorder-drain",
    "recorder-lock",
    "hazard-lock",
    "hazard-retire",
    "compute-texels",
    "compute-target-parts",
];
static TOTALS: [(AtomicU64, AtomicU64); NAMES.len()] =
    [const { (AtomicU64::new(0), AtomicU64::new(0)) }; NAMES.len()];
static PATCH_BYTES: [(AtomicU64, AtomicU64); 2] =
    [const { (AtomicU64::new(0), AtomicU64::new(0)) }; 2];
static TEXELS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static TARGET_PARTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

pub(crate) fn target_part(bytes: u64) {
    if super::on() {
        TARGET_PARTS[0].fetch_add(1, Ordering::Relaxed);
        TARGET_PARTS[1].fetch_add(bytes, Ordering::Relaxed);
    }
}

pub(crate) fn texels(bytes_read: u64, skipped: bool, checked_reuse: bool) {
    if super::on() {
        for (slot, value) in
            TEXELS
                .iter()
                .zip([1, skipped as u64, bytes_read, checked_reuse as u64])
        {
            slot.fetch_add(value, Ordering::Relaxed);
        }
    }
}

/// The old patch path copied the whole kept length for every known-range comparison.
pub(crate) fn patch_compared(bytes: usize) {
    patch_bytes(0, bytes);
}

/// Actual full replacements, including owned stream/checking results when unchanged.
pub(crate) fn patch_materialized(bytes: usize) {
    patch_bytes(1, bytes);
}

fn patch_bytes(index: usize, bytes: usize) {
    if super::on() {
        PATCH_BYTES[index].0.fetch_add(1, Ordering::Relaxed);
        PATCH_BYTES[index]
            .1
            .fetch_add(bytes as u64, Ordering::Relaxed);
    }
}

/// A boundary is counted even when the operation returns an error.
pub(crate) struct Scope(Option<(Part, Instant)>);

/// A fine measure (`level.rs`): only with `PSXRS_LIFT_PROGRESS=2`.
pub(crate) fn scope(part: Part) -> Scope {
    Scope((super::on() && super::fine()).then(|| (part, Instant::now())))
}

impl Drop for Scope {
    fn drop(&mut self) {
        if let Some((part, start)) = self.0 {
            let (count, nanos) = &TOTALS[part as usize];
            count.fetch_add(1, Ordering::Relaxed);
            nanos.fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
        }
    }
}

pub(crate) fn timed<T>(part: Part, work: impl FnOnce() -> T) -> T {
    let _scope = scope(part);
    work()
}

/// Preserve the existing exclusive submit timers and additionally measure the whole boundary.
pub(crate) fn spent<T>(span: Span, work: impl FnOnce() -> T) -> T {
    let part = match span {
        Span::FirstPasses => Part::FirstPass,
        Span::Indices => Part::Indices,
        Span::Streams => Part::Streams,
        Span::Bindings => Part::Bindings,
        _ => return super::spent(span, work),
    };
    timed(part, || super::spent(span, work))
}

/// Taken only with the existing progress interval, never logged per draw.
pub(super) fn line() -> Option<String> {
    let mut values = Vec::new();
    for (name, (count, nanos)) in NAMES.iter().zip(&TOTALS) {
        let calls = count.swap(0, Ordering::Relaxed);
        let time = Duration::from_nanos(nanos.swap(0, Ordering::Relaxed));
        if calls != 0 {
            values.push(format!(
                "{name} {calls} {:.3} ms",
                time.as_secs_f64() * 1000.0
            ));
        }
    }
    for (name, (count, bytes)) in ["patch-compared", "patch-materialized"]
        .iter()
        .zip(&PATCH_BYTES)
    {
        let calls = count.swap(0, Ordering::Relaxed);
        let bytes = bytes.swap(0, Ordering::Relaxed);
        if calls != 0 {
            values.push(format!("{name} {calls} {bytes} bytes"));
        }
    }
    let [uses, skipped, read, checked] = TEXELS.each_ref().map(|it| it.swap(0, Ordering::Relaxed));
    if uses != 0 {
        values.push(format!(
            "texels {uses} uses {skipped} skips {read} bytes-read {checked} checked-reuses"
        ));
    }
    let [parts, bytes] = TARGET_PARTS
        .each_ref()
        .map(|it| it.swap(0, Ordering::Relaxed));
    if parts != 0 {
        values.push(format!(
            "target-part-images {parts} {bytes} allocated-bytes"
        ));
    }
    if values.is_empty() {
        return None;
    }
    let unix = std::time::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_millis();
    Some(format!(
        "lift progress draw path inclusive wall unix_ms {unix}: {}",
        values.join(", ")
    ))
}
