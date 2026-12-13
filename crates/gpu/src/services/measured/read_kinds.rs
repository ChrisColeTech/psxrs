//! What each kind of draw read has cost since the run began, in time and bytes, for the frame
//! rows (`PSXRS_LIFT_FRAMES`). Always on, unlike the rest of `measured`: a counted read is two
//! clock reads and two relaxed adds. Only the outermost counted call counts, so a read inside
//! another is not counted twice. PS4 only: a PS5 draw's reads are in `Gfx10Times`.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::{Kind, Span};

#[path = "look_buckets.rs"]
mod buckets;

/// The kinds, in `measured::Kind`'s order, then program code and the write watch's looks
/// (time only: a look reads no bytes).
pub const READ_KINDS: [&str; 7] = [
    "textures",
    "streams",
    "indices",
    "buffers",
    "descriptors",
    "programs",
    "looks",
];
pub(crate) const PROGRAMS: usize = 5;
pub(crate) const LOOKS: usize = 6;

/// Each kind's nanoseconds and bytes.
static EVER: [(AtomicU64, AtomicU64); READ_KINDS.len()] =
    [const { (AtomicU64::new(0), AtomicU64::new(0)) }; READ_KINDS.len()];

thread_local! {
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

/// Does `work`, which reads `bytes` bytes of kind `index` (into `READ_KINDS`), and counts it.
pub(crate) fn counted<T>(index: usize, bytes: u64, work: impl FnOnce() -> T) -> T {
    outer(index, bytes, None, work)
}

fn outer<T>(index: usize, bytes: u64, kind: Option<buckets::Kind>, work: impl FnOnce() -> T) -> T {
    if INSIDE.replace(true) {
        return work();
    }
    let trace = kind.filter(|_| buckets::enabled());
    let sampled = trace.is_some() && buckets::begin();
    let start = Instant::now();
    let result = work();
    let end = Instant::now();
    let took = end.duration_since(start).as_nanos() as u64;
    INSIDE.set(false);
    let (nanoseconds, counted) = &EVER[index];
    nanoseconds.fetch_add(took, Ordering::Relaxed);
    counted.fetch_add(bytes, Ordering::Relaxed);
    if let Some(kind) = trace {
        buckets::finish(kind, sampled, end, took);
    }
    result
}

/// Does `work`, which reads `bytes` bytes at `address` for a draw: counted by kind, and
/// measured in detail once measuring is on.
pub(crate) fn read<T>(kind: Kind, address: u64, bytes: u64, work: impl FnOnce() -> T) -> T {
    counted(kind as usize, bytes, || {
        super::measured_read(kind, address, bytes, work)
    })
}

/// Does `work` and adds its own time, without the timers inside it, to `span`. A watch look
/// is also counted.
pub(crate) fn spent<T>(span: Span, work: impl FnOnce() -> T) -> T {
    let kind = match span {
        Span::Looks => buckets::Kind::Texture,
        Span::LoneLooks => buckets::Kind::Lone,
        Span::ProgramLooks => buckets::Kind::Program,
        _ => return super::measured_span(span, work),
    };
    outer(LOOKS, 0, Some(kind), || super::measured_span(span, work))
}

pub(crate) fn batch<T>(members: usize, work: impl FnOnce() -> T) -> T {
    outer(LOOKS, 0, Some(buckets::Kind::Batch(members)), || {
        super::measured_span(Span::Looks, work)
    })
}

/// Each kind's time and bytes since the run began.
pub fn read_kinds() -> [(Duration, u64); READ_KINDS.len()] {
    let each = |(nanoseconds, bytes): &(AtomicU64, AtomicU64)| {
        let time = Duration::from_nanos(nanoseconds.load(Ordering::Relaxed));
        (time, bytes.load(Ordering::Relaxed))
    };
    [0, 1, 2, 3, 4, 5, 6].map(|index| each(&EVER[index]))
}

#[cfg(test)]
#[path = "tests/read_kinds.rs"]
mod tests;
