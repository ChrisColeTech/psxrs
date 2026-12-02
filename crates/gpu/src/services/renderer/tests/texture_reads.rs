#![allow(clippy::expect_used)]

//! The compare as it reads ("(f)"), with no device: memory that counts its reads, changes
//! between them, or refuses some.

use std::sync::Mutex;

use os::{GuestAccess, RegistryError};

use super::compare;
use crate::constants::TEXTURE_BLOCK_BYTES;
use crate::services::renderer::pool::Pool;

const BLOCK: usize = TEXTURE_BLOCK_BYTES;

/// Guest memory from address 0: every read's range, a change made after a given read, and a
/// range it refuses.
#[derive(Default)]
struct Guest {
    bytes: Mutex<Vec<u8>>,
    reads: Mutex<Vec<(u64, usize)>>,
    /// After the read with this number, this byte is flipped.
    change: Option<(usize, usize)>,
    /// A read that touches this address fails.
    refused: Option<u64>,
}

impl Guest {
    fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes: Mutex::new(bytes),
            ..Self::default()
        }
    }

    fn reads(&self) -> Vec<(u64, usize)> {
        self.reads.lock().expect("reads").clone()
    }

    /// How many times each byte was read.
    fn per_byte(&self) -> Vec<u32> {
        let mut counts = vec![0; self.bytes.lock().expect("bytes").len()];
        for (at, length) in self.reads() {
            for count in &mut counts[at as usize..at as usize + length] {
                *count += 1;
            }
        }
        counts
    }
}

impl GuestAccess for Guest {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let end = address + bytes.len() as u64;
        if self.refused.is_some_and(|at| (address..end).contains(&at)) {
            let range = format!("{address:#x}+{:#x}", bytes.len());
            return Err(RegistryError::new("test", "read", range));
        }
        let mut memory = self.bytes.lock().expect("bytes");
        bytes.copy_from_slice(&memory[address as usize..end as usize]);
        let mut reads = self.reads.lock().expect("reads");
        reads.push((address, bytes.len()));
        if let Some((after, at)) = self.change
            && reads.len() == after
        {
            memory[at] ^= 0xff;
        }
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new("test", "write", "read only"))
    }
}

fn pattern(length: usize) -> Vec<u8> {
    (0..length)
        .map(|index| (index * 7 + index / 251) as u8)
        .collect()
}

/// The lengths: shorter than a block, one and two blocks, and a shorter last block.
const LENGTHS: [usize; 4] = [BLOCK / 3, BLOCK, 2 * BLOCK, 2 * BLOCK + 4096 + 3];

#[test]
fn unchanged_memory_keeps_the_bytes_and_every_byte_is_read_once() {
    for length in LENGTHS {
        let kept = pattern(length);
        let guest = Guest::new(kept.clone());
        let found = compare(&kept, (&guest, &mut Pool::default()), 0).expect("read");
        assert!(found.is_none(), "{length}: unchanged");
        assert!(guest.per_byte().iter().all(|count| *count == 1), "{length}");
        let blocks = length.div_ceil(BLOCK);
        assert_eq!(guest.reads().len(), blocks, "{length}: one read a block");
    }
}

/// Each change to the first and the last byte of each block gives exactly memory's bytes,
/// with every byte read once.
#[test]
fn a_change_at_either_end_of_any_block_gives_memorys_bytes() {
    for length in LENGTHS {
        let kept = pattern(length);
        let starts = (0..length).step_by(BLOCK);
        let ends = starts.clone().map(|start| (start + BLOCK).min(length) - 1);
        for changed in starts.chain(ends) {
            let mut memory = kept.clone();
            memory[changed] ^= 0x5a;
            let guest = Guest::new(memory.clone());
            let found = compare(&kept, (&guest, &mut Pool::default()), 0).expect("read");
            assert_eq!(found.as_deref(), Some(&memory[..]), "{length}, {changed}");
            let counts = guest.per_byte();
            let what = format!("{length}, byte {changed}: each byte read once");
            assert!(counts.iter().all(|count| *count == 1), "{what}");
        }
    }
}

/// Memory that changes after the block that differed was read: the new bytes are that block
/// as compared, and the change in it later isn't seen, because it is never read again.
#[test]
fn a_block_that_differed_is_never_read_again() {
    let kept = pattern(3 * BLOCK);
    let mut memory = kept.clone();
    memory[BLOCK + 5] ^= 1;
    let mut guest = Guest::new(memory.clone());
    // After the second read (block 1), a byte of block 1 changes again.
    guest.change = Some((2, BLOCK + 9));
    let found = compare(&kept, (&guest, &mut Pool::default()), 0).expect("read");
    assert_eq!(
        found.as_deref(),
        Some(&memory[..]),
        "block 1 as it was read"
    );
    assert_eq!(
        guest.reads(),
        [(0, BLOCK), (BLOCK as u64, BLOCK), (2 * BLOCK as u64, BLOCK)]
    );
}

/// A change to a block after it was compared isn't in this use's bytes (it read them
/// before), but a block read after a change is.
#[test]
fn a_change_after_a_block_was_compared_shows_in_the_next_use() {
    let kept = pattern(2 * BLOCK);
    let mut guest = Guest::new(kept.clone());
    guest.change = Some((1, 7));
    let first = compare(&kept, (&guest, &mut Pool::default()), 0).expect("read");
    assert!(first.is_none(), "block 0 matched when it was read");
    let second = compare(&kept, (&guest, &mut Pool::default()), 0).expect("read");
    let mut memory = kept;
    memory[7] ^= 0xff;
    assert_eq!(second.as_deref(), Some(&memory[..]));
}

/// A refused block, whether it matched so far or comes after one that differed, gives the
/// error of one read of the whole range: today's text, which names its length.
#[test]
fn a_failed_read_names_the_whole_range_and_keeps_no_part() {
    let kept = pattern(3 * BLOCK);
    let whole = Guest {
        refused: Some(2 * BLOCK as u64 + 1),
        ..Guest::new(kept.clone())
    };
    let wanted = whole
        .read(0, &mut vec![0; kept.len()])
        .expect_err("refused");
    let wanted = crate::model::Error::Guest(wanted.to_string()).to_string();
    for differing in [None, Some(BLOCK)] {
        let mut memory = kept.clone();
        if let Some(at) = differing {
            memory[at] ^= 1;
        }
        let guest = Guest {
            refused: whole.refused,
            ..Guest::new(memory)
        };
        let error = compare(&kept, (&guest, &mut Pool::default()), 0).expect_err("refused");
        assert_eq!(error.to_string(), wanted, "{differing:?}");
        assert!(wanted.contains(&format!("{:#x}", kept.len())), "{wanted}");
    }
}
