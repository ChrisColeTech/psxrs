//! Synthetic records for `lane_records.rs` (docs/waves/W1c.md §2). A dump holds no memory, so
//! every descriptor the program names (`shader::dispatch_reads`) is made again in the test's
//! 2 MiB of guest memory, each in its own 32 KiB area. A V# in user data keeps its dumped
//! stride, swizzle and format words, its base moved (every other one 4 bytes off the device's
//! alignment, so the lane path copies it) and its range capped at the area, and one behind a
//! pointer has a stride of 256, past any record a dumped program reads (with none, or a short
//! one, the lanes of an indexed store write over each other's bytes, and which lands last is
//! the device's choice, on both paths); a T# is the 8 x 8
//! RGBA8 texture of `wave_images`; an S# in user data keeps its dumped words. A descriptor
//! behind a pointer sits in a table area the pointer is made to name. Every other word of
//! memory is a small integer (0-15), so a loop bound read from memory stays small.

use std::collections::BTreeMap;

use shader::{DescriptorKind, WordPath};

use super::compute_dumps::Dumped;
use super::wave_memory::{GUEST, Memory};
use super::{wave_images, wave_programs};

pub const AREA: u64 = 0x8000;
pub const WORDS: usize = (2 << 20) / 4;
/// The stride of a V# behind a pointer, whose real one the dump does not hold.
const TABLE_STRIDE: u32 = 256;

/// What a synthetic record writes: the user data, and guest words by address.
pub struct Record {
    pub user: Vec<u32>,
    pub words: BTreeMap<u64, u32>,
    next: u64,
    buffers: u32,
    tables: BTreeMap<(u8, Vec<u32>), u64>,
}

impl Record {
    pub fn area(&mut self) -> u64 {
        self.next += AREA;
        assert!(self.next + AREA <= GUEST + (2 << 20), "out of areas");
        self.next
    }

    /// The table behind the pointer at `register` and the first `hops`, made on first use.
    pub fn table(&mut self, register: u8, hops: &[u32]) -> u64 {
        if let Some(at) = self.tables.get(&(register, hops.to_vec())) {
            return *at;
        }
        let at = self.area();
        let (low, high) = (at as u32, (at >> 32) as u32);
        match hops.split_last() {
            None => {
                let r = usize::from(register);
                self.user[r] = low;
                self.user[r + 1] = self.user[r + 1] & !0xffff | high;
            }
            Some((last, before)) => {
                let holder = self.table(register, before) + u64::from(*last) * 4;
                self.words.insert(holder, low);
                self.words.insert(holder + 4, high);
            }
        }
        self.tables.insert((register, hops.to_vec()), at);
        at
    }

    /// Puts `words` at `path`.
    fn put(&mut self, path: &WordPath, words: &[u32]) {
        let r = usize::from(path.register);
        match path.hops.split_last() {
            None => self.user[r..r + words.len()].copy_from_slice(words),
            Some((last, before)) => {
                let at = self.table(path.register, before) + u64::from(*last) * 4;
                for (i, word) in (0..).zip(words) {
                    self.words.insert(at + 4 * i, *word);
                }
            }
        }
    }

    fn descriptor(&mut self, kind: DescriptorKind, path: &WordPath) {
        let base = self.area();
        let dumped = (path.hops.is_empty())
            .then(|| self.user.get(usize::from(path.register)..))
            .flatten()
            .map(|it| it.iter().take(kind.dwords()).copied().collect::<Vec<_>>());
        let words: Vec<u32> = match kind {
            DescriptorKind::Buffer => {
                let base = base + 4 * u64::from(self.buffers % 2);
                self.buffers += 1;
                let mut words = wave_programs::buffer(base, AREA as u32 - 4);
                if let Some(old) = dumped.filter(|it| it.len() == 4) {
                    let stride = old[1] >> 16 & 0x3fff;
                    words[1] |= old[1] & 0xffff_0000;
                    words[2] = old[2].min((AREA as u32 - 4) / stride.max(1));
                    words[3] = old[3];
                } else {
                    // No dumped words: a stride, so an indexed access's lanes part.
                    words[1] |= TABLE_STRIDE << 16;
                    words[2] = (AREA as u32 - 4) / TABLE_STRIDE;
                }
                words
            }
            DescriptorKind::Image { short } => {
                let texture = wave_images::texture(base);
                texture[..if short { 4 } else { 8 }].to_vec()
            }
            DescriptorKind::Sampler => match dumped.filter(|it| it.len() == 4) {
                Some(old) => old,
                None => wave_images::sampler().to_vec(),
            },
        };
        self.put(path, &words);
    }

    /// The word at `at` before the dispatch.
    pub fn before(&self, at: u64) -> u32 {
        self.words.get(&at).copied().unwrap_or(small(at))
    }

    /// The guest memory the record lays out.
    pub fn memory(&self) -> Memory {
        let mut memory = Memory::new();
        for word in 0..WORDS as u64 {
            let at = GUEST + 4 * word;
            memory.put(at, self.before(at));
        }
        memory
    }
}

fn small(address: u64) -> u32 {
    let hash = (address as u32 / 4).wrapping_mul(0x9e37_79b9);
    hash >> 28
}

/// The record of `dumped`, or why there is none.
pub fn record(dumped: &Dumped) -> Result<Record, String> {
    let reads = shader::dispatch_reads(&dumped.binary, dumped.resources)
        .map_err(|error| error.to_string())?;
    let mut record = Record {
        user: dumped.binary.registers.user_sgprs.clone(),
        words: BTreeMap::new(),
        next: GUEST,
        buffers: 0,
        tables: BTreeMap::new(),
    };
    let mut done = Vec::new();
    for read in reads {
        let path = read.path.ok_or("a descriptor no path names")?;
        if !done.contains(&path) {
            record.descriptor(read.kind, &path);
            done.push(path);
        }
    }
    Ok(record)
}
