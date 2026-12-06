//! A draw's depth and stencil surface (`depth.rs`): 32-bit float depth with stencil, in 64 KiB
//! depth blocks, one level, one layer and one sample. reference-matched: rps5e
//! `ps5gpu/src/render/mod.rs:1276-1367` and AnyPS5 `Graphics/src/State.cpp:491-647`.

use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::model::gfx10::surfaces::{BLOCK_BYTES, DEPTH_BLOCKS, Format, Layout, Target};

const FLOAT_DEPTH: u32 = 3;
const SWIZZLE_BITS: u32 = 0x1f0;
/// In `DB_Z_INFO`, HTILE is on; in `DB_STENCIL_INFO`, stencil is kept out of it.
pub(super) const HTILE: u32 = 1 << 29;
/// How precisely HTILE keeps a depth range.
const RANGE_PRECISION: u32 = 1 << 31;

pub(super) fn surface(reader: Reader<'_>) -> Result<Target, Error> {
    let bits = 3 | SWIZZLE_BITS | HTILE | RANGE_PRECISION | DEPTH_COMPRESSION_HINTS;
    let depth = reader.only(DEPTH_INFO, bits, "a depth surface")?;
    let stencil = reader.only(STENCIL_INFO, 1 | SWIZZLE_BITS | HTILE, "a stencil surface")?;
    let swizzle = |info: u32| info >> 4 & 0x1f;
    let blocks = [depth, stencil]
        .iter()
        .all(|info| swizzle(*info) == DEPTH_BLOCKS);
    if depth & 3 != FLOAT_DEPTH || stencil & 1 == 0 || !blocks {
        return refuse(format!(
            "a depth and stencil surface: context registers {DEPTH_INFO:#x} and \
             {STENCIL_INFO:#x} are {depth:#x} and {stencil:#x}"
        ));
    }
    reader.equals(DEPTH_VIEW, 0, "a depth surface's view")?;
    let base = |index| reader.address(DEPTH_BASES + index, DEPTH_BASES_HIGH + index);
    let bases = [base(0)?, base(1)?, base(2)?, base(3)?];
    let [address, stencil, ..] = bases;
    let placed = |base: u64| base != 0 && base.is_multiple_of(BLOCK_BYTES);
    if bases[2..] != bases[..2] || !placed(address) || !placed(stencil) {
        return refuse(format!(
            "a depth and stencil surface read at {address:#x} and {stencil:#x}, and written at \
             {:#x} and {:#x}",
            bases[2], bases[3]
        ));
    }
    let htile = match depth & HTILE {
        0 => 0,
        _ => reader.address(HTILE_BASE, HTILE_BASE_HIGH)?,
    };
    if depth & HTILE != 0 && htile == 0 {
        return refuse("a depth surface with HTILE on and no address for it");
    }
    let size = reader.only(DEPTH_SIZE, 0x3fff_3fff, "a depth surface's size")?;
    let layout = Layout {
        width: (size & 0x3fff) + 1,
        height: (size >> 16 & 0x3fff) + 1,
        swizzle: DEPTH_BLOCKS,
        format: Format::Depth(FLOAT_DEPTH),
        htile,
        stencil,
    };
    Ok(Target { address, layout })
}
