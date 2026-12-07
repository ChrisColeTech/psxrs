//! The free ranges of one block of memory: taken first fit, and given back merged with the
//! free ranges they touch.

use std::collections::BTreeMap;

#[derive(Debug)]
pub(in crate::services::platform) struct FreeRanges {
    /// By where each starts: its length. No two touch.
    free: BTreeMap<u64, u64>,
    #[cfg(test)]
    size: u64,
}

impl FreeRanges {
    /// All of `size` bytes free.
    pub fn new(size: u64) -> Self {
        let free = match size {
            0 => BTreeMap::new(),
            _ => BTreeMap::from([(0, size)]),
        };
        Self {
            free,
            #[cfg(test)]
            size,
        }
    }

    /// Where `length` bytes start, taken from the first free range they fit in; `None` when
    /// none fits. An empty range takes nothing and never fits.
    pub fn take(&mut self, length: u64) -> Option<u64> {
        let found = self
            .free
            .iter()
            .find(|(_, free)| **free >= length && length > 0);
        let (start, free) = found.map(|(start, free)| (*start, *free))?;
        self.free.remove(&start);
        if free > length {
            self.free.insert(start + length, free - length);
        }
        Some(start)
    }

    /// As `take`, starting at a multiple of `alignment` (a power of two); the bytes skipped
    /// before it stay free.
    pub fn take_aligned(&mut self, length: u64, alignment: u64) -> Option<u64> {
        let fits = |(start, free): (&u64, &u64)| {
            let at = start.next_multiple_of(alignment);
            (length > 0 && at + length <= start + free).then_some((*start, *free, at))
        };
        let (start, free, at) = self.free.iter().find_map(fits)?;
        self.free.remove(&start);
        if at > start {
            self.free.insert(start, at - start);
        }
        if start + free > at + length {
            self.free.insert(at + length, start + free - at - length);
        }
        Some(at)
    }

    /// Gives back what `take` gave: `length` bytes at `start`.
    pub fn give(&mut self, start: u64, length: u64) {
        let (mut from, mut merged) = (start, length);
        let before = self.free.range(..start).next_back();
        if let Some((&at, &free)) = before.filter(|(at, free)| **at + **free == start) {
            self.free.remove(&at);
            (from, merged) = (at, merged + free);
        }
        if let Some(free) = self.free.remove(&(start + length)) {
            merged += free;
        }
        self.free.insert(from, merged);
    }

    /// Whether all of it is free.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.free.get(&0) == Some(&self.size)
    }

    /// The free ranges, in order.
    #[cfg(test)]
    pub fn ranges(&self) -> Vec<(u64, u64)> {
        self.free
            .iter()
            .map(|(start, free)| (*start, *free))
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/free_ranges.rs"]
mod tests;
