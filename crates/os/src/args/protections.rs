//! The protection the guest asked for, per range, with its GPU bits: what a backend's pages
//! cannot say. A backend sets it when it maps or protects and forgets it when it unmaps, so a
//! hole's entry, left by a protect call that skipped the hole, is replaced by the next mapping.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use crate::RegistryError;

const CPU_READ: u32 = 0x1;
const CPU_WRITE: u32 = 0x2;
const CPU_EXECUTE: u32 = 0x4;
const GPU_READ: u32 = 0x10;
const GPU_WRITE: u32 = 0x20;
/// (write bit, read bit) of the CPU, and of the two other units whose bits the kernel keeps.
const READ_OF_WRITE: [(u32, u32); 3] = [(CPU_WRITE, CPU_READ), (0x80, 0x40), (0x200, 0x100)];

/// Start of each range to its end and the protection asked for.
type Ranges = BTreeMap<u64, (u64, u32)>;

#[derive(Default)]
pub struct Protections(Mutex<Ranges>);

impl Protections {
    /// Page access: readable, writable, executable.
    pub const READ: u32 = 1;
    pub const WRITE: u32 = 2;
    pub const EXECUTE: u32 = 4;

    /// What the host's pages must allow for a guest protection: the GPU's access goes through
    /// the same pages as the CPU's, and write includes read.
    /// reference-matched: rps5e `ps5hle/memory.rs:238-254`, shadPS4Plus `core/memory.cpp:804-829`.
    pub fn access(protection: u32) -> u32 {
        let has = |bits| protection & bits != 0;
        let mut access = 0;
        if has(CPU_WRITE | GPU_WRITE) {
            access |= Self::READ | Self::WRITE;
        }
        if has(CPU_READ | GPU_READ) {
            access |= Self::READ;
        }
        if has(CPU_EXECUTE) {
            access |= Self::EXECUTE;
        }
        access
    }

    pub fn set(&self, start: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        let mut ranges = self.ranges()?;
        let end = start.saturating_add(size);
        cut(&mut ranges, start, end);
        if start < end {
            ranges.insert(start, (end, protection));
        }
        Ok(())
    }

    pub fn forget(&self, start: u64, size: u64) -> Result<(), RegistryError> {
        let mut ranges = self.ranges()?;
        cut(&mut ranges, start, start.saturating_add(size));
        Ok(())
    }

    /// What a query reports for `address`: the protection asked for, with the read bit of every
    /// write bit. `None` where nothing was mapped or protected by a call.
    /// reference-matched: rps5e `ps5hle/memory.rs:224-236` (PS5 13.60), shadPS4Plus
    /// `core/memory.cpp:804-807` (the CPU's bits).
    pub fn reported(&self, address: u64) -> Result<Option<u32>, RegistryError> {
        let ranges = self.ranges()?;
        let found = ranges.range(..=address).next_back();
        Ok(found.filter(|(_, (end, _))| address < *end).map(|entry| {
            let asked = entry.1.1;
            READ_OF_WRITE
                .iter()
                .filter(|(write, _)| asked & write != 0)
                .fold(asked, |reported, (_, read)| reported | read)
        }))
    }

    /// The recorded range that holds `address`: its start, its end and the reported protection.
    /// `None` where nothing was mapped or protected by a call.
    pub fn region(&self, address: u64) -> Result<Option<(u64, u64, u32)>, RegistryError> {
        let ranges = self.ranges()?;
        let found = ranges.range(..=address).next_back();
        Ok(found
            .filter(|(_, (end, _))| address < *end)
            .map(|(&start, &(end, protection))| {
                let reported = READ_OF_WRITE
                    .iter()
                    .filter(|(write, _)| protection & write != 0)
                    .fold(protection, |reported, (_, read)| reported | read);
                (start, end, reported)
            }))
    }

    fn ranges(&self) -> Result<MutexGuard<'_, Ranges>, RegistryError> {
        self.0
            .lock()
            .map_err(|_| RegistryError::new("guest memory", "protections", "lock poisoned"))
    }
}

/// Takes `[start, end)` out of the ranges, keeping what lies on either side of it. The ranges
/// never overlap, so only the last one starting before `start` and those starting inside can
/// cross it: looking at every range below `end` made each mapping cost as many steps as there
/// were mappings (GTA VI's 30,000 at start-up took over 30 s).
fn cut(ranges: &mut Ranges, start: u64, end: u64) {
    if start >= end {
        return;
    }
    let before = ranges.range(..start).next_back();
    let inside = ranges.range(start..end);
    let crossed: Vec<_> = before
        .into_iter()
        .chain(inside)
        .filter(|(_, (finish, _))| *finish > start)
        .map(|(&first, &(finish, protection))| (first, finish, protection))
        .collect();
    for (first, finish, protection) in crossed {
        ranges.remove(&first);
        if first < start {
            ranges.insert(first, (start, protection));
        }
        if finish > end {
            ranges.insert(end, (finish, protection));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Protections;

    #[test]
    fn the_latest_call_wins_and_the_rest_of_a_range_keeps_its_protection() {
        let kept = Protections::default();
        kept.set(0x4000, 0x10000, 0x33).expect("map");
        kept.set(0x8000, 0x4000, 0x11).expect("protect");
        let reported = |address| kept.reported(address).expect("reported");
        assert_eq!(reported(0x3fff), None);
        assert_eq!(reported(0x7fff), Some(0x33));
        assert_eq!(reported(0x8000), Some(0x11));
        assert_eq!(reported(0xbfff), Some(0x11));
        assert_eq!(reported(0xc000), Some(0x33));
        kept.forget(0x6000, 0x4000).expect("unmap");
        assert_eq!(reported(0x5fff), Some(0x33));
        assert_eq!(reported(0x6000), None);
        assert_eq!(reported(0x9fff), None);
        assert_eq!(reported(0xa000), Some(0x11));
        assert_eq!(reported(0x14000), None);
    }

    /// A cut over several ranges keeps both ends; 50,000 mappings one after another (GTA VI
    /// makes 30,000 at start-up) take a moment, not one step per mapping already made.
    #[test]
    fn a_cut_keeps_both_ends_and_many_mappings_stay_cheap() {
        let kept = Protections::default();
        for index in 0..50_000u64 {
            kept.set(0x10_0000 + index * 0x4000, 0x4000, 0x33)
                .expect("map");
        }
        kept.set(0x10_2000, 0x8000, 0x11)
            .expect("protect across three");
        let reported = |address| kept.reported(address).expect("reported");
        assert_eq!(reported(0x10_1fff), Some(0x33));
        assert_eq!(reported(0x10_2000), Some(0x11));
        assert_eq!(reported(0x10_9fff), Some(0x11));
        assert_eq!(reported(0x10_a000), Some(0x33));
        kept.forget(0x10_0000, 50_000 * 0x4000).expect("unmap all");
        assert_eq!(reported(0x10_a000), None);
    }

    /// The pairs are the reference's console measurements (`reported_protection_adds_read...`).
    #[test]
    fn a_write_bit_is_reported_with_its_read_bit() {
        let kept = Protections::default();
        for (asked, reported) in [(0x12, 0x13), (0x20, 0x20), (0x82, 0xc3), (0x2a2, 0x3e3)] {
            kept.set(0x4000, 0x4000, asked).expect("protect");
            assert_eq!(kept.reported(0x4000).expect("reported"), Some(reported));
        }
    }

    #[test]
    fn the_pages_allow_what_the_cpu_or_the_gpu_may_do() {
        let (read, write) = (Protections::READ, Protections::WRITE);
        for (asked, access) in [
            (0, 0),
            (0x11, read),
            (0x10, read),
            (0x12, read | write),
            (0x20, read | write),
            (0x05, read | Protections::EXECUTE),
            (0x40, 0),
        ] {
            assert_eq!(Protections::access(asked), access, "{asked:#x}");
        }
    }
}
