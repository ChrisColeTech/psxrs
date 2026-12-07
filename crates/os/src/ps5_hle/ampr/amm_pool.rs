//! The AMM's automatic pool and partially resident (PRT) ranges, and how its mapping commands
//! run. Direct memory given to AMM for automatic use (`sceAmprAmmGiveDirectMemory`, usage 1)
//! is free backing; `AllocatePaForPrt` takes it first fit for the unbacked pages of a PRT range
//! and maps them, `MapAsPrt` and `UnmapToPrt` unmap a range and give its backing back. A
//! range the pool cannot cover is EAGAIN, with nothing taken. psxrs has no physical aliasing
//! (a map is fresh, zeroed memory), so the backing is bookkeeping: how much a title may map.
//! reference-matched: rps5e `ps5hle/ampr/amm.rs` (pool, first fit, PRT ranges, the
//! protection normalization and the AllocatePaForPrt rules).

use std::collections::BTreeMap;

use super::amm_ranges::{add, cut, remove};
use super::buffer::AmmKind;
use crate::mapper::{GuestMapper, in_amm_window};

pub(super) const INVALID: u64 = 0x8002_0016;
pub(super) const TRY_AGAIN: u64 = 0x8002_0023;
const FAULT: u64 = 0x8002_000e;
pub(super) const PAGE: u64 = 0x4000;

/// AMM protection bits: CPU read, write, execute; GPU read, write; AMPR read, write; ACP
/// read, write. The AMPR and ACP ones are CPU access for psxrs (its engines run on the CPU).
const CPU: u32 = 0x07;
const GPU: u32 = 0x30;
const READS: u32 = 0x140;
const WRITES: u32 = 0x280;
const READ: u32 = 0x01;
const WRITE: u32 = 0x02;
/// The bits a protection may have.
pub(super) const VALID: u32 = 0x3f3;

/// The guest protection an AMM protection gives.
pub(super) fn guest_protection(amm: u32) -> u32 {
    let mut bits = amm & (CPU | GPU);
    if amm & READS != 0 {
        bits |= READ;
    }
    if amm & WRITES != 0 {
        bits |= READ | WRITE;
    }
    bits
}

#[derive(Default)]
pub(super) struct Pool {
    /// Free automatic backing: physical start to length, coalesced.
    free: BTreeMap<u64, u64>,
    /// Backed pages: guest address to length and physical start.
    backed: BTreeMap<u64, (u64, u64)>,
    /// Partially resident ranges: start to length, coalesced.
    prt: BTreeMap<u64, u64>,
}

impl Pool {
    pub(super) fn give(&mut self, start: u64, length: u64) {
        add(&mut self.free, start, length);
    }

    pub(super) fn free_bytes(&self) -> u64 {
        self.free.values().sum()
    }

    /// `size` bytes of free backing, first fit; None (nothing taken) when it is short.
    fn take(&mut self, size: u64) -> Option<Vec<(u64, u64)>> {
        let (mut ranges, mut left) = (Vec::new(), size);
        for (&start, &length) in &self.free {
            let part = left.min(length);
            ranges.push((start, part));
            left -= part;
            if left == 0 {
                break;
            }
        }
        if left != 0 {
            return None;
        }
        ranges
            .iter()
            .for_each(|&(s, l)| remove(&mut self.free, s, l));
        Some(ranges)
    }

    /// The backed pieces of `[address, address + size)`, clipped: (address, length).
    fn backed_in(&self, address: u64, size: u64) -> Vec<(u64, u64, u64)> {
        let end = address + size;
        let first = self.backed.range(..address).next_back().map(|(&at, _)| at);
        let from = first.unwrap_or(address);
        (self.backed.range(from..end))
            .filter(|&(&at, &(length, _))| at + length > address)
            .map(|(&at, &(length, physical))| {
                let (start, stop) = (at.max(address), (at + length).min(end));
                (start, stop - start, physical + (start - at))
            })
            .collect()
    }

    /// Gives the backing of `[address, address + size)` back; whether there was any.
    fn release(&mut self, address: u64, size: u64) -> bool {
        let pieces = self.backed_in(address, size);
        for &(start, length, physical) in &pieces {
            cut(&mut self.backed, start, length);
            add(&mut self.free, physical, length);
        }
        !pieces.is_empty()
    }

    pub(super) fn is_prt(&self, address: u64, size: u64) -> bool {
        let below = self.prt.range(..=address).next_back();
        below.is_some_and(|(&start, &length)| start + length >= address + size)
    }
}

/// Runs one AMM command: 0, or the code its submission reports.
pub(super) fn execute(
    pool: &mut Pool,
    mapper: &dyn GuestMapper,
    (kind, address, size): (AmmKind, u64, u64),
    protection: u32,
) -> u64 {
    let aligned = address.is_multiple_of(PAGE) && size.is_multiple_of(PAGE) && size != 0;
    if !aligned || !in_amm_window(address, size) {
        return INVALID;
    }
    let done = match kind {
        AmmKind::MapAsPrt | AmmKind::UnmapToPrt => {
            let unmap = pool.release(address, size);
            add(&mut pool.prt, address, size);
            if unmap {
                mapper.unmap(address, size)
            } else {
                Ok(())
            }
        }
        AmmKind::AllocatePaForPrt if !pool.is_prt(address, size) => return INVALID,
        AmmKind::AllocatePaForPrt => {
            match allocate(pool, mapper, (address, size), guest_protection(protection)) {
                Ok(code) => return code,
                Err(error) => Err(error),
            }
        }
    };
    match done {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("ampr: AMM {kind:?} {address:#x}+{size:#x}: {error}");
            FAULT
        }
    }
}

/// Backed pages take `protection`; each unbacked run is backed from the pool and mapped.
fn allocate(
    pool: &mut Pool,
    mapper: &dyn GuestMapper,
    (address, size): (u64, u64),
    protection: u32,
) -> Result<u64, crate::RegistryError> {
    let (end, mut at) = (address + size, address);
    let mut runs = Vec::new();
    for (start, length, _) in pool.backed_in(address, size) {
        if start > at {
            runs.push((at, start - at, false));
        }
        runs.push((start, length, true));
        at = start + length;
    }
    if at < end {
        runs.push((at, end - at, false));
    }
    for (start, length, backed) in runs {
        if backed {
            mapper.protect(start, length, protection)?;
            continue;
        }
        let Some(ranges) = pool.take(length) else {
            let free = pool.free_bytes();
            eprintln!("ampr: AMM back {start:#x}+{length:#x}: the pool has {free:#x} bytes free");
            return Ok(TRY_AGAIN);
        };
        if let Err(error) = mapper.map(start, length, protection) {
            ranges.iter().for_each(|&(s, l)| add(&mut pool.free, s, l));
            return Err(error);
        }
        let mut cursor = start;
        for (physical, part) in ranges {
            pool.backed.insert(cursor, (part, physical));
            cursor += part;
        }
    }
    Ok(0)
}

#[cfg(test)]
#[path = "tests/amm_pool.rs"]
mod tests;
