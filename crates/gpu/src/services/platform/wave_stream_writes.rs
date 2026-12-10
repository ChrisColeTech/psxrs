//! What the wave-model runs since the last retirement may write in guest memory
//! (docs/waves/W3.md §3): the ranges their stores' V#s cover, or any memory when one of them
//! couldn't be bounded, and the labels and copies the queue makes after them.

/// Guest ranges (address, bytes).
type Ranges = Vec<(u64, u64)>;

/// The most distinct ranges kept before the runs count as writing any memory.
const MOST_RANGES: usize = 256;

#[derive(Default)]
pub(crate) struct Writes {
    /// Some run may write any guest memory.
    any: bool,
    ranges: Ranges,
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
                let kept = ranges.iter().filter(|(_, bytes)| *bytes > 0);
                for &range in kept {
                    if !self.ranges.contains(&range) {
                        self.ranges.push(range);
                    }
                }
                // Past this many a look costs more than the wait it may save.
                if self.ranges.len() > MOST_RANGES {
                    self.any = true;
                    self.ranges.clear();
                }
            }
        }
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
            || (self.ranges.iter()).any(|&range| overlaps(range, address, length))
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
    pub fn planned(&self) -> &[(u64, u64)] {
        &self.ranges
    }

    /// What the queued labels and copies leave in the dword at `address`: `None` when none
    /// writes it, `Some(None)` when a copy or a part of a label does.
    pub fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        let covers =
            |&&(at, bytes, _): &&(u64, u64, Option<u32>)| overlaps((at, bytes), address, 4);
        let (at, _, value) = *self.queued.iter().rfind(covers)?;
        Some(value.filter(|_| at == address))
    }
}

#[cfg(test)]
#[path = "tests/wave_stream_writes.rs"]
mod tests;
