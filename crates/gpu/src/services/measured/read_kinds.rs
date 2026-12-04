//! What each kind of draw read has cost since the run began, in time and bytes, for the frame
//! rows (`PSXRS_LIFT_FRAMES`). Always on, unlike the rest of `measured`: a counted read is two
//! clock reads and two relaxed adds. Only the outermost counted call counts, so a read inside
//! another is not counted twice. PS4 only: a PS5 draw's reads are in `Gfx10Times`.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::{Kind, Span};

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
    if INSIDE.replace(true) {
        return work();
    }
    let start = Instant::now();
    let result = work();
    let took = start.elapsed().as_nanos() as u64;
    INSIDE.set(false);
    let (nanoseconds, counted) = &EVER[index];
    nanoseconds.fetch_add(took, Ordering::Relaxed);
    counted.fetch_add(bytes, Ordering::Relaxed);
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
    match span {
        Span::Looks | Span::LoneLooks | Span::ProgramLooks => {
            counted(LOOKS, 0, || super::measured_span(span, work))
        }
        _ => super::measured_span(span, work),
    }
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
