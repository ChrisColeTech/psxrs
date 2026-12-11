//! The hash of the renderer's own maps (kept reads, pipelines, modules): their keys are this
//! process's own data and are looked up several times a draw, so they need no keyed hash.
//! The standard one (SipHash) was 7 ms of a First Light frame's 1,535 draws
//! (docs/waves/FPS-FL.md step 8). Each word is folded in with a rotate, an exclusive or and a
//! multiply by an odd constant; the product's high bits, which every input bit reaches, are
//! turned down to where the table takes its index from.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A map keyed by the renderer's own data.
pub(crate) type KeyMap<K, V> = HashMap<K, V, BuildHasherDefault<Folded>>;

/// 2^64 over the golden ratio, odd: consecutive keys land far apart.
const FACTOR: u64 = 0x9e37_79b9_7f4a_7c15;
/// How far the product is turned so its high bits become the low ones.
const TURN: u32 = 26;

#[derive(Clone, Copy, Default)]
pub(crate) struct Folded(u64);

impl Folded {
    fn fold(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(FACTOR);
    }
}

impl Hasher for Folded {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.fold(u64::from_le_bytes(*word));
        }
        if !rest.is_empty() {
            let mut last = [0u8; 8];
            last[..rest.len()].copy_from_slice(rest);
            self.fold(u64::from_le_bytes(last));
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.fold(u64::from(value));
    }

    fn write_u16(&mut self, value: u16) {
        self.fold(u64::from(value));
    }

    fn write_u32(&mut self, value: u32) {
        self.fold(u64::from(value));
    }

    fn write_u64(&mut self, value: u64) {
        self.fold(value);
    }

    fn write_usize(&mut self, value: usize) {
        self.fold(value as u64);
    }

    fn finish(&self) -> u64 {
        self.0.rotate_left(TURN)
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{BuildHasher, BuildHasherDefault};

    use super::{Folded, KeyMap};

    fn hash<T: std::hash::Hash>(value: &T) -> u64 {
        BuildHasherDefault::<Folded>::default().hash_one(value)
    }

    #[test]
    fn equal_keys_hash_alike_and_near_ones_apart() {
        let key = |tail: u8| (vec![1u8, 2, 3, 4, 5, 6, 7, 8, tail], [7u32, 8, 9], 3u32);
        assert_eq!(hash(&key(9)), hash(&key(9)));
        assert_ne!(hash(&key(9)), hash(&key(10)));
        // A byte string and the same one a zero longer differ (the length is hashed).
        assert_ne!(hash(&vec![1u8, 2, 3]), hash(&vec![1u8, 2, 3, 0]));
        assert_ne!(hash(&(1u64, 2u64)), hash(&(2u64, 1u64)));
    }

    /// Addresses a page apart and counts one apart both spread over a table's low index
    /// bits and its seven tag bits (the top ones).
    #[test]
    fn page_addresses_and_counts_spread_over_the_index_and_the_tag() {
        for step in [1u64, 0x1000, 0x10_0000] {
            let (mut low, mut high) = ([0u32; 256], [0u32; 128]);
            for index in 0..4096u64 {
                let hashed = hash(&(0x2_0000_0000 + index * step));
                low[(hashed & 0xff) as usize] += 1;
                high[(hashed >> 57) as usize] += 1;
            }
            // An even spread is 16 a slot and 32 a tag.
            assert!(
                low.iter().all(|&count| count < 64),
                "step {step:#x}: {low:?}"
            );
            assert!(
                high.iter().all(|&count| count < 128),
                "step {step:#x}: {high:?}"
            );
        }
    }

    #[test]
    fn a_map_with_it_finds_what_was_put_in() {
        let mut map: KeyMap<(Vec<u8>, u32), u32> = KeyMap::default();
        for index in 0..1000u32 {
            map.insert((index.to_le_bytes().to_vec(), index), index);
        }
        assert_eq!(map.len(), 1000);
        assert!((0..1000u32).all(|it| map.get(&(it.to_le_bytes().to_vec(), it)) == Some(&it)));
    }
}
