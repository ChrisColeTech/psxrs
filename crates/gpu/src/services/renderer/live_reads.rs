//! The guest memory that draws not yet finished read as they run (`Bound::Guest`: the buffer
//! is the guest's own memory, imported, so the device reads it when the draw runs, not when
//! it is recorded). A write the host makes there before the draw has run would change what
//! the draw reads, so the draws finish first; a write anywhere else waits for nothing
//! (docs/waves/FPS-FL.md step 6). The ranges are whole bound buffers, so this errs towards
//! waiting; past `MOST` ranges every write waits, as all did before.

use std::collections::BTreeMap;

use super::request::{Bound, DrawRequest};

/// The most ranges kept apart.
const MOST: usize = 4096;

#[derive(Default)]
pub(super) struct LiveReads {
    /// Guest ranges by their first address, each with its end; no two overlap or touch.
    ranges: BTreeMap<u64, u64>,
    /// More ranges were read than are kept: any write may be to one.
    all: bool,
    /// One of the draws was recorded since the draws were last sent for a dispatch.
    unsent: bool,
}

impl LiveReads {
    /// Adds the guest buffers the draw reads as it runs.
    pub fn note(&mut self, request: &DrawRequest) {
        let stages = [Some(&request.vertex), request.pixel.as_ref()];
        for (_, bound) in stages.into_iter().flatten().flat_map(|stage| &stage.bound) {
            if let Bound::Guest(range) = bound {
                self.read(range.address, range.bytes);
            }
        }
    }

    /// A draw just recorded reads `bytes` at `address` as it runs.
    fn read(&mut self, address: u64, bytes: u64) {
        self.add(address, bytes);
        self.unsent = true;
    }

    /// Whether one of the draws has been recorded since this was last asked: a dispatch, which
    /// the device runs in the queue's order, needs those sent before it and no others. The
    /// ranges stay until the draws finish: a host write still waits for them.
    pub fn unsent(&mut self) -> bool {
        std::mem::take(&mut self.unsent)
    }

    fn add(&mut self, address: u64, bytes: u64) {
        if self.all || bytes == 0 {
            return;
        }
        let (mut from, mut to) = (address, address.saturating_add(bytes));
        // The ranges it overlaps or touches become one with it.
        while let Some((&at, &end)) = self.ranges.range(..=to).next_back()
            && end >= from
        {
            if at <= from && to <= end {
                return;
            }
            self.ranges.remove(&at);
            (from, to) = (from.min(at), to.max(end));
        }
        self.ranges.insert(from, to);
        self.all = self.ranges.len() > MOST;
    }

    /// Whether any draw since the last `clear` reads guest memory as it runs.
    pub fn any(&self) -> bool {
        self.all || !self.ranges.is_empty()
    }

    /// Whether a host write of `written` (address, bytes; anywhere, for `None`) may change
    /// what one of the draws reads.
    pub fn read_at(&self, written: Option<(u64, u64)>) -> bool {
        let Some((address, bytes)) = written else {
            return self.any();
        };
        let end = address.saturating_add(bytes.max(1));
        let before = self.ranges.range(..end).next_back();
        self.all || before.is_some_and(|(_, &to)| to > address)
    }

    /// The draws have finished.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::{LiveReads, MOST};

    #[test]
    fn a_write_waits_only_where_a_draw_reads_as_it_runs() {
        let mut live = LiveReads::default();
        assert!(!live.any() && !live.read_at(None) && !live.read_at(Some((0x1000, 4))));
        live.add(0x1000, 0x100);
        live.add(0x1040, 0x10);
        live.add(0x8000, 0x10);
        live.add(0x0f00, 0x400);
        let ranges: Vec<(u64, u64)> = live.ranges.iter().map(|(&at, &to)| (at, to)).collect();
        assert_eq!(
            ranges,
            [(0x0f00, 0x1300), (0x8000, 0x8010)],
            "overlapping ones are one"
        );
        assert!(
            live.any() && live.read_at(None),
            "a write somewhere unknown waits"
        );
        assert!(live.read_at(Some((0x12fc, 8))) && live.read_at(Some((0x0efc, 8))));
        assert!(!live.read_at(Some((0x1300, 4))) && !live.read_at(Some((0x0efc, 4))));
        live.clear();
        assert!(!live.any() && !live.read_at(Some((0x1000, 4))));
    }

    /// Before the change every dispatch after one such draw sent the draws and waited for
    /// the recorder again (416 times a First Light frame).
    #[test]
    fn a_dispatch_sends_the_draws_once_until_another_reads_live() {
        let mut live = LiveReads::default();
        assert!(!live.unsent());
        live.read(0x1000, 0x10);
        assert!(live.unsent(), "the draw is not on the queue yet");
        assert!(
            !live.unsent(),
            "it was sent: the next dispatch sends nothing"
        );
        assert!(
            live.read_at(Some((0x1008, 4))),
            "a host write still waits for it"
        );
        live.read(0x1000, 0x10);
        assert!(
            live.unsent(),
            "another draw reads the same bytes: it is sent too"
        );
        live.read(0x2000, 0x10);
        live.clear();
        assert!(!live.unsent(), "finished draws need no send");
    }

    #[test]
    fn past_the_most_ranges_kept_every_write_waits() {
        let mut live = LiveReads::default();
        for index in 0..=MOST as u64 {
            assert!(!live.read_at(Some((0xffff_0000, 4))));
            live.add(index * 0x1000, 0x10);
        }
        assert!(live.all && live.read_at(Some((0xffff_0000, 4))));
        live.clear();
        assert!(!live.read_at(Some((0xffff_0000, 4))));
    }
}
