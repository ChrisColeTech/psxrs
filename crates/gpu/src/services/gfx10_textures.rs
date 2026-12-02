//! How a PS5 title's texture reads repeat, since they were last taken: for a developer's
//! progress line. A range is a texture's address and its length in bytes. A read is "again in
//! the same draw" when that draw already read the range, and "again in the same buffer" when
//! an earlier draw of the same buffer did. Only counting: nothing here skips a read.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

/// The ranges read in the buffer, and in the draw, that are open on this thread.
#[derive(Default)]
struct Open {
    buffer: HashSet<(u64, u64)>,
    draw: HashSet<(u64, u64)>,
}

thread_local! {
    static OPEN: RefCell<Open> = RefCell::default();
}

/// Reads, then those again in the same draw, then those again in the same buffer.
static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// The counts at one moment.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Gfx10Textures {
    pub reads: u64,
    pub same_draw: u64,
    pub same_buffer: u64,
}

/// A buffer starts on this thread: nothing has been read in it.
pub(crate) fn buffer_starts() {
    OPEN.with_borrow_mut(|open| {
        open.buffer.clear();
        open.draw.clear();
    });
}

/// A draw starts on this thread.
pub(crate) fn draw_starts() {
    OPEN.with_borrow_mut(|open| open.draw.clear());
}

impl Open {
    /// Notes a read of `range`: which count it adds to besides the reads, if any.
    fn read(&mut self, range: (u64, u64)) -> Option<usize> {
        let in_draw = !self.draw.insert(range);
        let in_buffer = !self.buffer.insert(range);
        match (in_draw, in_buffer) {
            (true, _) => Some(1),
            (false, true) => Some(2),
            (false, false) => None,
        }
    }
}

/// A texture's range is read.
pub(crate) fn read(address: u64, bytes: u64) {
    let again = OPEN.with_borrow_mut(|open| open.read((address, bytes)));
    COUNTS[0].fetch_add(1, Ordering::Relaxed);
    if let Some(which) = again {
        COUNTS[which].fetch_add(1, Ordering::Relaxed);
    }
}

/// The counts since the last call.
pub fn take_gfx10_textures() -> Gfx10Textures {
    let [reads, same_draw, same_buffer] = COUNTS
        .each_ref()
        .map(|count| count.swap(0, Ordering::Relaxed));
    Gfx10Textures {
        reads,
        same_draw,
        same_buffer,
    }
}

#[cfg(test)]
#[path = "tests/gfx10_textures.rs"]
mod tests;
