//! What a PS4 submit reads and does, for a developer's progress lines. Nothing is measured
//! until `start_measuring`: until then, each hook costs one relaxed load. Nothing here
//! decides what is drawn. A submit's measurements stay with its thread, and are added to the
//! shared totals when it ends, so a line has whole submits only. PS5 submits aren't measured.

pub(crate) mod bind_drains;
pub(crate) mod draw_path;
mod kinds;
mod level;
mod lines;
mod open;
mod packets;
pub(crate) mod read_kinds;
pub(crate) mod reuse;
pub(crate) mod same_draw;
mod totals;

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::services::renderer::request::TextureKey;
use kinds::Place;
pub(crate) use kinds::{Compared, Kind, Span};
pub use level::start_measuring;
use level::{fine, on};
use open::{Frame, Open, Seen};
pub(crate) use packets::packet;
/// `read` and `spent` also count each kind of read for the frame rows (`read_kinds`).
pub(crate) use read_kinds::{read, spent};
use totals::Totals;

/// The flips shown since measuring started.
static FLIPS: AtomicU64 = AtomicU64::new(0);
/// The finished submits, and what the last of them read.
static DONE: LazyLock<Mutex<(Totals, Seen)>> = LazyLock::new(Mutex::default);

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

fn done() -> MutexGuard<'static, (Totals, Seen)> {
    DONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Does `note` for the submit that is open on this thread, when there is one.
fn with<T>(note: impl FnOnce(&mut Open) -> T) -> Option<T> {
    match on() {
        true => OPEN.with_borrow_mut(|open| open.as_mut().map(note)),
        false => None,
    }
}

/// As `with`, for work whose own time is worth knowing: every timer leaves it out.
fn tracked(note: impl FnOnce(&mut Open)) {
    with(|open| {
        let start = Instant::now();
        note(open);
        open.tracked(start.elapsed());
    });
}

/// What the submits that ended since the last call did, as short lines; none when nothing is
/// measured.
pub fn take_measures() -> Vec<String> {
    match on() {
        true => {
            let mut lines = std::mem::take(&mut done().0).lines();
            let others = reuse::line().into_iter().chain(bind_drains::line());
            lines.extend(draw_path::line().into_iter().chain(others));
            lines
        }
        false => Vec::new(),
    }
}

/// Does `work` and adds its own time, without the timers inside it, to `span`.
fn measured_span<T>(span: Span, work: impl FnOnce() -> T) -> T {
    if !span.measured() {
        return work();
    }
    let Some(outer) = with(|open| open.enter(Some(span))) else {
        return work();
    };
    let start = Instant::now();
    let result = work();
    let all = start.elapsed();
    with(|open| open.leave(outer, all));
    result
}

/// A flip's picture is presented. One flip may do it twice: only whether any did matters.
pub(super) fn flip() {
    if on() {
        FLIPS.fetch_add(1, Ordering::Relaxed);
    }
}

/// A phase starts. The timer that it is in leaves its time out.
pub(super) fn enter_phase() -> Option<Frame> {
    with(|open| open.enter(None))
}

/// A phase that took `all` ended: the part of it spent measuring, which its line leaves out.
pub(super) fn leave_phase(outer: Option<Frame>, all: Duration) -> Duration {
    let cost = outer.and_then(|outer| with(|open| open.leave(outer, all)));
    cost.unwrap_or_default()
}

/// The executor writes `bytes` bytes at `address`.
pub(crate) fn write(address: u64, bytes: usize) {
    tracked(|open| open.write(address, bytes as u64));
}

/// Draws with `draw`, then gives the draw's data to `keep` ("frees": its buffers are kept for
/// later reads, and anything else is freed).
pub(crate) fn draw<R, T>(request: R, draw: impl FnOnce(&R) -> T, keep: impl FnOnce(R)) -> T {
    let drawn = spent(Span::DeviceSetup, || draw(&request));
    spent(Span::Frees, || keep(request));
    drawn
}

/// Does `work`, which reads `bytes` bytes at `address` for a draw. A fine measure.
fn measured_read<T>(kind: Kind, address: u64, bytes: u64, work: impl FnOnce() -> T) -> T {
    if !on() || !fine() {
        return work();
    }
    let start = Instant::now();
    let result = work();
    let took = start.elapsed();
    tracked(|open| {
        same_draw::note(open, Place(kind, address, bytes), took);
        open.read(Place(kind, address, bytes), took);
    });
    result
}

/// A draw used a texture with this many bytes; `compared` is how they compared with the kept
/// ones. A fine measure.
pub(crate) fn texture(key: &TextureKey, bytes: usize, compared: impl FnOnce() -> Compared) {
    if !fine() {
        return;
    }
    tracked(|open| open.texture(key, bytes as u64, compared()));
}

/// A draw's pixel program was loaded; its hash is from its binary-info record.
pub(crate) fn pixel_program(hash: u64) {
    tracked(|open| open.totals.pixel_program(hash));
}

/// This thread's submit, until it is dropped, on every path.
pub(crate) struct Submit(Instant);

/// Starts measuring a submit, under the renderer's lock (waiting for that isn't its time).
pub(crate) fn submit() -> Option<Submit> {
    on().then(|| {
        let before = std::mem::take(&mut done().1);
        let open = Open::new(before, FLIPS.load(Ordering::Relaxed));
        OPEN.set(Some(open));
        Submit(Instant::now())
    })
}

impl Drop for Submit {
    fn drop(&mut self) {
        let all = self.0.elapsed();
        if let Some(open) = OPEN.take() {
            let (totals, seen) = open.close(all);
            let mut done = done();
            done.0.add(&totals);
            done.1 = seen;
        }
    }
}

/// Measuring is one switch for the whole program, so only the tests holding this turn it on,
/// one at a time, and each finds only its own submits in the totals.
#[cfg(test)]
static ALONE: Mutex<()> = Mutex::new(());

/// Measuring on, alone, from nothing.
#[cfg(test)]
pub(crate) fn measuring_alone() -> MutexGuard<'static, ()> {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    start_measuring(true);
    std::mem::take(&mut *done());
    alone
}

/// Each timer's count and own time in the submits that ended since the last take.
#[cfg(test)]
pub(crate) fn taken_spans() -> Vec<(u64, Duration)> {
    std::mem::take(&mut done().0).spans.to_vec()
}

#[cfg(test)]
#[path = "tests/times.rs"]
mod tests;
