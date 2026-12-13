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
/// The GPU addresses 40 bits (shadPS4 `core/kernel/vm_map.h:151`).
const GPU_REACH: u64 = 1 << 40;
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

    /// Diagnostic only: observe explicit coverage without waiting for a protection change.
    pub fn word_snapshot(&self, at: u64) -> &'static str {
        let Ok(ranges) = self.0.try_lock() else {
            return "rights-busy";
        };
        match ranges.range(..=at).next_back() {
            Some((_, &(end, bits))) if at < end => {
                if end - at < 4 {
                    "partial"
                } else if Self::access(bits) & Self::WRITE == 0 {
                    "readonly"
                } else {
                    "writable"
                }
            }
            _ => "absent",
        }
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

    /// The ranges recorded with a GPU bit (read or write) below the GPU's 40-bit reach, ranges
    /// that meet joined: the memory the console's GPU may read or write.
    /// reference-matched: shadPS4 `core/kernel/vm_map.h:150-153` (`IsGpuMapping`), which maps
    /// only such entries for its GPU (`vm_map.cpp:374-376`) and unmaps them when a protect
    /// takes the bits away (`vm_map.cpp:741-748`).
    pub fn gpu_runs(&self) -> Result<Vec<(u64, u64)>, RegistryError> {
        let ranges = self.ranges()?;
        let mut runs: Vec<(u64, u64)> = Vec::new();
        let gpu = (ranges.iter())
            .filter(|(_, (_, protection))| protection & (GPU_READ | GPU_WRITE) != 0)
            .map(|(&start, &(end, _))| (start, end.min(GPU_REACH)))
            .filter(|(start, end)| start < end);
        for (start, end) in gpu {
            match runs.last_mut() {
                Some((first, bytes)) if *first + *bytes == start => *bytes += end - start,
                _ => runs.push((start, end - start)),
            }
        }
        Ok(runs)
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
#[path = "tests/protections.rs"]
mod tests;
