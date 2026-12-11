//! What the write tracker (`track.rs`) remembers per 16 KiB page: the report that last found it
//! written (0: never looked at, so written), and the hot-page counts (`constants::track`
//! `HOT_HARVESTS`, `HOT_SKIP`): written looks in a row, and looks left unarmed. One `u64` a
//! page, in chunks made as pages are first used, so a 1 TiB window costs what is looked at.

/// Pages per chunk.
const CHUNK: u64 = 4096;
const LAST_BITS: u32 = 48;
const LAST: u64 = (1 << LAST_BITS) - 1;

/// One page's entry.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Seen {
    pub last: u64,
    pub streak: u8,
    pub skip: u8,
}

impl Seen {
    fn packed(self) -> u64 {
        (self.last & LAST) | u64::from(self.streak) << LAST_BITS | u64::from(self.skip) << 56
    }

    fn unpacked(word: u64) -> Self {
        Self {
            last: word & LAST,
            streak: (word >> LAST_BITS) as u8,
            skip: (word >> 56) as u8,
        }
    }
}

#[derive(Default)]
pub(super) struct Table {
    chunks: Vec<Option<Box<[u64]>>>,
}

impl Table {
    /// The page's entry; a page never used has the default (never looked at).
    pub fn get(&self, page: u64) -> Seen {
        let chunk = self
            .chunks
            .get((page / CHUNK) as usize)
            .and_then(Option::as_ref);
        chunk.map_or_else(Seen::default, |chunk| {
            Seen::unpacked(chunk[(page % CHUNK) as usize])
        })
    }

    pub fn set(&mut self, page: u64, seen: Seen) {
        let index = (page / CHUNK) as usize;
        if self.chunks.len() <= index {
            self.chunks.resize_with(index + 1, || None);
        }
        let chunk = self.chunks[index].get_or_insert_with(|| vec![0; CHUNK as usize].into());
        chunk[(page % CHUNK) as usize] = seen.packed();
    }
}

/// The runs of consecutive pages in `pages` (ascending): (first, count).
pub(super) fn runs(pages: &[u64]) -> impl Iterator<Item = (u64, u64)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        let first = *pages.get(at)?;
        let mut count = 1;
        while pages.get(at + count as usize) == Some(&(first + count)) {
            count += 1;
        }
        at += count as usize;
        Some((first, count))
    })
}
