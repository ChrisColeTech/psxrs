//! Where lane dispatches are ordered (docs/waves/ISSREF.md item 2). The console runs the
//! dispatches of one queue without waiting for each other, so a game orders them only where it
//! means to. On a driver that runs a compute encoder's dispatches concurrently (`Context::
//! orders_by_range`, MoltenVK), a lane dispatch waits for those before it only where its
//! ranges meet theirs: it reads what one of them stored, or stores where one of them read or
//! stored. A dispatch whose memory is not all named by ranges (GDS, group memory, images)
//! waits for all before it and is waited for by all after it. Elsewhere, and for the
//! wave-model dispatches, every dispatch is followed by a barrier, as before.

/// The lane dispatches recorded since the last barrier in the open run. Each call is given
/// `by_range`, `Context::orders_by_range`: barriers only where ranges meet.
#[derive(Debug, Default)]
pub(crate) struct Order {
    /// The run (`WaveStream::opened`) the ranges are of; a new run begins with a barrier.
    opened: u64,
    /// Read and stored ranges, each `[start, end)`.
    reads: Vec<(u64, u64)>,
    writes: Vec<(u64, u64)>,
    /// A dispatch since the last barrier touches memory no range names.
    whole: bool,
    /// Any dispatch since the last barrier.
    pending: bool,
}

/// A lane dispatch's memory: its read ranges and stored ranges (`(address, bytes)`), and
/// whether it touches memory no range names.
pub(crate) struct Touches<'a> {
    pub reads: &'a [(u64, u64)],
    pub writes: &'a [(u64, u64)],
    pub whole: bool,
}

fn meets(ranges: &[(u64, u64)], (address, bytes): (u64, u64)) -> bool {
    let end = address.saturating_add(bytes);
    ranges
        .iter()
        .any(|&(start, until)| address < until && start < end)
}

impl Order {
    fn clear(&mut self) {
        self.reads.clear();
        self.writes.clear();
        self.whole = false;
        self.pending = false;
    }

    /// Before a lane dispatch in run `opened`: whether it needs a barrier before it.
    pub fn before_lane(&mut self, by_range: bool, opened: u64, touches: &Touches<'_>) -> bool {
        if !by_range {
            return false;
        }
        if opened != self.opened {
            self.clear();
            self.opened = opened;
        }
        let read_after_write = touches.reads.iter().any(|it| meets(&self.writes, *it));
        let write_after_any =
            (touches.writes.iter()).any(|it| meets(&self.writes, *it) || meets(&self.reads, *it));
        let conflict = touches.whole || self.whole || read_after_write || write_after_any;
        let barrier = conflict && self.pending;
        if barrier {
            self.clear();
        }
        let span = |&(address, bytes): &(u64, u64)| (address, address.saturating_add(bytes));
        self.reads.extend(touches.reads.iter().map(span));
        self.writes.extend(touches.writes.iter().map(span));
        self.whole |= touches.whole;
        self.pending = true;
        barrier
    }

    /// After a lane dispatch: whether it is followed by a barrier (the form without ranges).
    pub fn after_lane(by_range: bool) -> bool {
        !by_range
    }

    /// Before a wave-model dispatch in run `opened`, which reads any memory: whether lane
    /// dispatches before it still need a barrier. It is followed by its own barrier, so
    /// nothing is pending after it.
    pub fn before_whole(&mut self, by_range: bool, opened: u64) -> bool {
        let barrier = by_range && self.pending && opened == self.opened;
        self.clear();
        self.opened = opened;
        barrier
    }
}

#[cfg(test)]
#[path = "tests/wave_order.rs"]
mod tests;
