//! The console's gfx-address tag.
//!
//! A title that hands a buffer to the GPU forms a second address for it by setting bits 40-41
//! to `2`: `gfx = 0x2_0000_0000_00 | cpu`. Second Son's own heap pointer `0x8_8388_7020`
//! appears as `0x208_8388_7020` in the table it indexes, and its GNM shader register blocks
//! carry `0x2_03c0_1690_0` for the CPU address `0x3_c001_6900` (the run's `PSXRS_DIAG_TAG`
//! writes). The tag is not a mask over a pointer: a tagged value is a CPU address only when the
//! guest has committed and CPU-mapped the same low range. `resolve` asks the backend's recorded
//! protections, so a tagged value that names GPU-side memory (uncommitted, or committed for the
//! GPU alone) is refused by name instead of dereferenced.
//!
//! reference-matched: the tag is the console's user-area address, `0x1000_0000_0000..
//! 0x5fff_ffff_ffff` (docs/waves/M7.md §21.3), and the low 40 bits are the address the title
//! keeps for the CPU. The `2 << 40` value itself is measured from the title's data (the shader
//! register blocks), not invented.

use crate::{Args, RegistryError};

/// The gfx-address tag: bits 40-41, separated from the 40-bit CPU address below them.
pub const TAG: u64 = 2 << 40;
/// The width of the CPU address a gfx address carries.
pub const LOW_BITS: u32 = 40;
/// The low bits a gfx address carries.
pub const LOW_MASK: u64 = (1 << LOW_BITS) - 1;
const TAG_BITS: u64 = 0b11 << LOW_BITS;
/// The guest protection bits for the CPU's read and write (`Protections::reported`).
const CPU_READ: u32 = 0x1;
const CPU_WRITE: u32 = 0x2;

/// Whether `address` has the gfx tag in bits 40-41.
pub fn tagged(address: u64) -> bool {
    address & TAG_BITS == TAG
}

/// The CPU address a gfx address carries below the tag.
pub fn low(address: u64) -> u64 {
    address & LOW_MASK
}

/// The CPU address a gfx-tagged address names, when the guest has committed a range there and
/// the CPU may `write` (else read) it. `None` for an untagged address, for a low address nothing
/// maps, and for one committed for the GPU alone.
///
/// The recorded range's protection is the guest's own (`Args::memory_region`); a range no HLE
/// call recorded (the image, a stack, the data page) is accepted only when the backend says the
/// host pages are committed, which is the same CPU-accessible memory.
pub fn resolve(
    args: &dyn Args,
    address: u64,
    size: u64,
    write: bool,
) -> Result<Option<u64>, RegistryError> {
    if !tagged(address) {
        return Ok(None);
    }
    let cpu = low(address);
    let allowed = match args.memory_region(cpu)? {
        Some((_, _, protection)) => protection & if write { CPU_WRITE } else { CPU_READ } != 0,
        None => args.is_mapped(cpu, size)?,
    };
    Ok(allowed.then_some(cpu))
}

#[cfg(test)]
mod tests {
    use super::{LOW_MASK, TAG, low, tagged};

    #[test]
    fn only_bits_forty_and_forty_one_make_a_gfx_address() {
        assert!(tagged(TAG | 0x8_8388_7020));
        assert!(tagged(TAG | low(0x208_8388_7020)));
        assert!(!tagged(0x8_8388_7020));
        assert!(!tagged(3 << 40));
        assert_eq!(low(TAG | 0x8_8388_7020), 0x8_8388_7020);
        assert_eq!(LOW_MASK, 0xff_ffff_ffff);
    }
}
