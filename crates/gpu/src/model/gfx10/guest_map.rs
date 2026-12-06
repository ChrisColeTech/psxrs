//! The guest map's words (`shader::guest_map`, docs/waves/RDNA.md batch 12): a directory entry
//! for each GiB a live view touches, a slot for each 64 KiB granule of those GiBs holding the
//! device address an import gives it, and the bits a dispatch sets in it. Slot 0 always exists.

use shader::guest_map::{
    DIRECTORY, DIRECTORY_ENTRIES, GIB_SHIFT, GRANULE_SHIFT, GRANULES_PER_GIB, SLOT_COUNT, SLOTS,
    SPARE_ADDRESS, STATUS, read_bits, wanted_bits, words,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GuestMap {
    /// The GiBs with a view, in order; GiB `gibs[i]` has slots from `i * GRANULES_PER_GIB`.
    gibs: Vec<u32>,
}

impl GuestMap {
    /// For views of `(address, bytes)`; GiBs past the directory are left out (a read there is
    /// `UNMAPPED`).
    pub fn new(views: impl IntoIterator<Item = (u64, u64)>) -> Self {
        let mut gibs = Vec::new();
        for (address, bytes) in views.into_iter().filter(|view| view.1 > 0) {
            let (first, last) = (address >> GIB_SHIFT, (address + bytes - 1) >> GIB_SHIFT);
            let inside = (first..=last).filter(|gib| *gib < u64::from(DIRECTORY_ENTRIES));
            gibs.extend(inside.filter_map(|gib| u32::try_from(gib).ok()));
        }
        gibs.sort_unstable();
        gibs.dedup();
        Self { gibs }
    }

    pub fn slots(&self) -> u32 {
        (self.gibs.len() as u32 * GRANULES_PER_GIB).max(1)
    }

    /// The first byte of the granule slot `slot` stands for.
    pub fn granule(&self, slot: u32) -> Option<u64> {
        let gib = *self.gibs.get((slot / GRANULES_PER_GIB) as usize)?;
        let inside = u64::from(slot % GRANULES_PER_GIB) << GRANULE_SHIFT;
        Some((u64::from(gib) << GIB_SHIFT) + inside)
    }

    /// The words for a dispatch, cleared bits included: `device` gives the device address of
    /// an imported granule's first byte; `spare` is a dword any lane may load.
    pub fn bytes(&self, spare: u64, device: impl Fn(u64) -> Option<u64>) -> Vec<u8> {
        let slots = self.slots();
        let mut map = vec![0u32; words(slots) as usize];
        map[SLOT_COUNT as usize] = slots;
        map[SPARE_ADDRESS as usize] = spare as u32;
        map[SPARE_ADDRESS as usize + 1] = (spare >> u32::BITS) as u32;
        for (index, gib) in (0..).zip(&self.gibs) {
            map[(DIRECTORY + gib) as usize] = index * GRANULES_PER_GIB + 1;
        }
        for slot in 0..slots {
            let Some(address) = self.granule(slot).and_then(&device) else {
                continue;
            };
            let at = (SLOTS + 2 * slot) as usize;
            map[at] = address as u32;
            map[at + 1] = (address >> u32::BITS) as u32;
        }
        map.iter().flat_map(|word| word.to_le_bytes()).collect()
    }

    /// The status word a run left.
    pub fn status(bytes: &[u8]) -> u32 {
        word(bytes, STATUS)
    }

    /// The granules whose bit is set in the read bits (`wanted`: the wanted bits).
    pub fn granules(&self, bytes: &[u8], wanted: bool) -> Vec<u64> {
        let slots = self.slots();
        let first = match wanted {
            true => wanted_bits(slots),
            false => read_bits(slots),
        };
        let set = |slot: &u32| word(bytes, first + slot / u32::BITS) >> (slot % u32::BITS) & 1 != 0;
        (0..slots)
            .filter(set)
            .filter_map(|slot| self.granule(slot))
            .collect()
    }
}

fn word(bytes: &[u8], index: u32) -> u32 {
    let at = index as usize * 4;
    let Some(word) = bytes.get(at..at + 4) else {
        return 0;
    };
    u32::from_le_bytes([word[0], word[1], word[2], word[3]])
}

#[cfg(test)]
#[path = "tests/guest_map.rs"]
mod tests;
