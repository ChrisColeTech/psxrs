//! The tessellation factor ring and the off-chip hull shader parameters, which the driver keeps
//! for the tessellation stages. `sceAgcDriverSetTFRing(base, size)` refuses an empty ring
//! (`INVALID_ARGUMENT`) and keeps a new one; `sceAgcDriverGetTFRing(u64 *base, u32 *size)`
//! answers it, or the console's default before a title sets one (128 KiB at `0xf_f000_0000`).
//! `sceAgcDriverSetHsOffchipParam(a, b, c)` keeps its three values as they are. `tessellation`
//! answers all of them to whatever draws with the tessellation stages.
//!
//! reference-matched: rps5e `agc/driver.rs:615-693` (the default ring, the refusal, the
//! values kept). AnyPS5 does not have these calls.

use std::sync::atomic::{AtomicU64, Ordering};

use super::{INVALID_ARGUMENT, Row, value};
use crate::{Args, RegistryError};

const DEFAULT_BASE: u64 = 0xf_f000_0000;
const DEFAULT_SIZE: u64 = 0x2_0000;

static RING_BASE: AtomicU64 = AtomicU64::new(DEFAULT_BASE);
static RING_SIZE: AtomicU64 = AtomicU64::new(DEFAULT_SIZE);
static OFF_CHIP: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

/// The ring's base and size, and the three off-chip parameters, as last set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tessellation {
    pub ring_base: u64,
    pub ring_size: u32,
    pub off_chip: [u64; 3],
}

pub fn tessellation() -> Tessellation {
    Tessellation {
        ring_base: RING_BASE.load(Ordering::Acquire),
        ring_size: RING_SIZE.load(Ordering::Acquire) as u32,
        off_chip: [0, 1, 2].map(|index| OFF_CHIP[index].load(Ordering::Acquire)),
    }
}

pub(super) const FUNCTIONS: [Row; 3] = [
    ("XlNp7jzGiPo", "sceAgcDriverSetTFRing", 2, set_ring),
    ("e-YMQ+2tj9M", "sceAgcDriverGetTFRing", 2, get_ring),
    ("MM4IZSEYytQ", "sceAgcDriverSetHsOffchipParam", 3, |args| {
        for (index, slot) in OFF_CHIP.iter().enumerate() {
            slot.store(value(args, index), Ordering::Release);
        }
        Ok(0)
    }),
];

fn set_ring(args: &dyn Args) -> Result<u64, RegistryError> {
    let (base, size) = (value(args, 0), value(args, 1) as u32);
    if base == 0 || size == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    RING_BASE.store(base, Ordering::Release);
    RING_SIZE.store(size.into(), Ordering::Release);
    Ok(0)
}

fn get_ring(args: &dyn Args) -> Result<u64, RegistryError> {
    let (base, size) = (value(args, 0), value(args, 1));
    if base == 0 || size == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let now = tessellation();
    args.write_memory(base, &now.ring_base.to_le_bytes())?;
    args.write_memory(size, &now.ring_size.to_le_bytes())?;
    Ok(0)
}
