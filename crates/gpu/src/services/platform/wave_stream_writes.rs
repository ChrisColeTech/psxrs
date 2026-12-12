//! What the wave-model runs since the last retirement may write in guest memory
//! (docs/waves/W3.md §3): the ranges their stores' V#s cover, or any memory when one of them
//! couldn't be bounded, and the labels and copies the queue makes after them. A lane dispatch's
//! stored bindings are kept apart too: no status page tells of its writes (`wave_lane.rs`).

use std::collections::BTreeMap;

/// The most disjoint ranges kept before the runs count as writing any memory.
const MOST_RANGES: usize = 4096;

/// Disjoint guest ranges, start to end, merged as they are added: a look is logarithmic.
#[derive(Default)]
struct Spans(BTreeMap<u64, u64>);

impl Spans {
    fn insert(&mut self, at: u64, bytes: u64) {
        if bytes == 0 {
            return;
        }
        let (mut start, mut end) = (at, at.saturating_add(bytes));
        if let Some((&from, &to)) = self.0.range(..=start).next_back()
            && to >= start
        {
            (start, end) = (from, end.max(to));
        }
        let after: Vec<u64> = self.0.range(start..=end).map(|(&from, _)| from).collect();
        for from in after {
            end = self.0.remove(&from).map_or(end, |to| end.max(to));
        }
        self.0.insert(start, end);
    }

    fn overlaps(&self, address: u64, length: u64) -> bool {
        let end = address.saturating_add(length.max(1));
        let last = self.0.range(..end).next_back();
        last.is_some_and(|(_, &to)| to > address)
    }

    fn iter(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.0.iter().map(|(&from, &to)| (from, to - from))
    }
}

#[derive(Default)]
pub(crate) struct Writes {
    /// Some run may write any guest memory.
    any: bool,
    ranges: Spans,
    /// The lane dispatches' stored bindings, told to the write watch at the retirement.
    lane: Spans,
    /// Some run may read any guest memory (a wave-model dispatch reads it by address).
    reads_any: bool,
    /// What the runs read: a lane dispatch's bindings and a queued copy's source.
    reads: Spans,
    /// The labels and copies queued after the dispatches: a label's word with its range,
    /// `None` for a copy's.
    queued: Vec<(u64, u64, Option<u32>)>,
}

fn overlaps((at, bytes): (u64, u64), address: u64, length: u64) -> bool {
    address < at.saturating_add(bytes) && at < address.saturating_add(length.max(1))
}

impl Writes {
    /// A dispatch's writes: its ranges, or `None` for any memory.
    pub fn add(&mut self, ranges: Option<&[(u64, u64)]>) {
        match ranges {
            None => self.any = true,
            Some(ranges) => {
                for &(at, bytes) in ranges {
                    self.ranges.insert(at, bytes);
                }
                // Past this many a look costs more than the wait it may save.
                if self.ranges.0.len() > MOST_RANGES {
                    self.any = true;
                    self.ranges = Spans::default();
                }
            }
        }
    }

    /// A lane dispatch's stored binding: planned, and told to the write watch at retirement.
    pub fn stored(&mut self, address: u64, bytes: u64) {
        self.add(Some(&[(address, bytes)]));
        self.lane.insert(address, bytes);
    }

    /// The lane dispatches' stored ranges.
    pub fn lane_ranges(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.lane.iter()
    }

    /// A range a run reads, or `None` for any memory.
    pub fn read(&mut self, range: Option<(u64, u64)>) {
        match range {
            None => self.reads_any = true,
            Some((at, bytes)) => self.reads.insert(at, bytes),
        }
        if self.reads.0.len() > MOST_RANGES {
            self.reads_any = true;
            self.reads = Spans::default();
        }
    }

    /// What in the runs since the last retirement reaches a host access of `length` bytes at
    /// `address`, which then waits for them: a read waits for the runs that may write its
    /// bytes (`touch`), a write (`write`) also for those that may read them. Names the first
    /// test that holds (`PSXRS_DIAG_RETIRES`, FLWIN-REF R2).
    pub fn reaches(&self, address: u64, length: u64, write: bool) -> Option<&'static str> {
        if self.any {
            Some("a run may write any memory")
        } else if self.ranges.overlaps(address, length) {
            Some("a run stores there")
        } else if (self.queued_ranges()).any(|range| overlaps(range, address, length)) {
            Some("a queued label or copy writes there")
        } else if write && self.reads_any {
            Some("a run may read any memory")
        } else if write && self.reads.overlaps(address, length) {
            Some("a run reads there")
        } else {
            None
        }
    }

    /// What in the runs reaches a put-off end-of-pipe label whose proof is done (FLWIN-REF
    /// R2): the runs in flight were all sent after it. One that reads its bytes reads them
    /// unordered with the label on the console too. A stored binding is the whole V#, which
    /// a run may store into anywhere: the label's word is the guest's fence, which its later
    /// dispatches don't write, so only a writer that can't be bounded, or a queued label or
    /// copy of those bytes (a later fence there, which must not be undone), is waited for.
    pub fn reaches_label(&self, address: u64, length: u64) -> Option<&'static str> {
        if self.any {
            Some("a run may write any memory")
        } else if (self.queued_ranges()).any(|range| overlaps(range, address, length)) {
            Some("a queued label or copy writes there")
        } else {
            None
        }
    }

    /// The merged stored span holding `address`, for the diagnostic's log (`wave_flight.rs`).
    pub fn stored_span(&self, address: u64) -> Option<(u64, u64)> {
        let (&from, &to) = self.ranges.0.range(..=address).next_back()?;
        (to > address).then_some((from, to - from))
    }

    /// A label (`Some(value)`, 4 bytes) or a copy (`None`) the queue makes at `address`.
    pub fn queue(&mut self, address: u64, bytes: u64, value: Option<u32>) {
        self.queued.push((address, bytes, value));
    }

    /// The ranges the queued labels and copies write.
    pub fn queued_ranges(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.queued.iter().map(|&(at, bytes, _)| (at, bytes))
    }

    /// Whether anything recorded since the last retirement may write `length` bytes at
    /// `address`.
    pub fn touch(&self, address: u64, length: u64) -> bool {
        self.any
            || self.ranges.overlaps(address, length)
            || self
                .queued_ranges()
                .any(|range| overlaps(range, address, length))
    }

    /// The pages of `written` that nothing recorded since the last retirement may write: a
    /// write plan that missed them (`PSXRS_DIAG_WRITE_PLANS=1`).
    pub fn misses(&self, written: &[(u64, u64)]) -> Vec<(u64, u64)> {
        let missed = written
            .iter()
            .filter(|&&(at, bytes)| !self.touch(at, bytes));
        missed.copied().collect()
    }

    /// The planned ranges, for `misses`' log.
    pub fn planned(&self) -> Vec<(u64, u64)> {
        self.ranges.iter().collect()
    }

    /// What the queued labels and copies leave in the dword at `address`: `None` when nothing
    /// recorded writes it, `Some(None)` when a copy or a part of a label does, or a dispatch
    /// may (the word can't be read in order: `executor/wait_order.rs` reads memory as it is).
    pub fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        let covers =
            |&&(at, bytes, _): &&(u64, u64, Option<u32>)| overlaps((at, bytes), address, 4);
        match self.queued.iter().rfind(covers) {
            Some(&(at, _, value)) => Some(value.filter(|_| at == address)),
            None if self.any || self.ranges.overlaps(address, 4) => Some(None),
            None => None,
        }
    }
}

#[cfg(test)]
#[path = "tests/wave_stream_writes.rs"]
mod tests;
