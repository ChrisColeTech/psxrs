//! A draw's depth and stencil surface (`depth.rs`): 16-bit unorm or 32-bit float depth, the
//! latter with or without stencil (`device_format`), in 64 KiB depth blocks, one layer and one
//! sample; it may hold levels, one of which is drawn, never one in the mip tail
//! (`surfaces/levels.rs`). reference-matched: rps5e `ps5gpu/src/render/mod.rs:1276-1367` and
//! AnyPS5 `Graphics/src/State.cpp:491-647`.

use ash::vk;

use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::model::gfx10::surfaces::{BLOCK_BYTES, DEPTH_BLOCKS, Format, Layout, Target};

/// `DB_Z_INFO` formats: `Z_16` and `Z_32_FLOAT`.
const UNORM_DEPTH: u32 = 1;
const FLOAT_DEPTH: u32 = 3;
const SWIZZLE_BITS: u32 = 0x1f0;
/// In `DB_Z_INFO`, HTILE is on; in `DB_STENCIL_INFO`, stencil is kept out of it.
pub(super) const HTILE: u32 = 1 << 29;
/// How precisely HTILE keeps a depth range.
const RANGE_PRECISION: u32 = 1 << 31;
/// `DB_Z_INFO` bits 16-19, the surface's last level (`MAXMIP`); `DB_DEPTH_VIEW` bits 26-29,
/// the level drawn into (`MIPID`).
const MAX_LEVEL: u32 = 0xf << 16;
const VIEW_LEVEL: u32 = 0xf << 26;
/// `DB_DEPTH_VIEW` bits 24 and 25: the draw doesn't write depth, or stencil (`Z_READ_ONLY`,
/// `STENCIL_READ_ONLY`). reference-matched: AMD's register names; GTA VI sets bit 25 (0x2000000).
pub(super) const Z_READ_ONLY: u32 = 1 << 24;
pub(super) const STENCIL_READ_ONLY: u32 = 1 << 25;

/// The device's format of a surface: 16-bit unorm or 32-bit float depth, the latter with or
/// without 8-bit stencil. 16-bit depth with stencil has no format every device has (rps5e and
/// AnyPS5 use a wider one, which changes the depth's precision), so it is refused, as are the
/// invalid and the 24-bit depth formats (0, 2), which gfx10 has no surface for.
pub(super) fn device_format(depth: u32, stencil: bool) -> Option<vk::Format> {
    match (depth, stencil) {
        (UNORM_DEPTH, false) => Some(vk::Format::D16_UNORM),
        (FLOAT_DEPTH, false) => Some(vk::Format::D32_SFLOAT),
        (FLOAT_DEPTH, true) => Some(vk::Format::D32_SFLOAT_S8_UINT),
        _ => None,
    }
}

pub(super) fn surface(reader: Reader<'_>) -> Result<Target, Error> {
    let bits = 3 | SWIZZLE_BITS | MAX_LEVEL | HTILE | RANGE_PRECISION | DEPTH_COMPRESSION_HINTS;
    let depth = reader.only(DEPTH_INFO, bits, "a depth surface")?;
    let stencil = reader.only(STENCIL_INFO, 1 | SWIZZLE_BITS | HTILE, "a stencil surface")?;
    let swizzle = |info: u32| info >> 4 & 0x1f;
    let has_stencil = stencil & 1 != 0;
    let blocks =
        swizzle(depth) == DEPTH_BLOCKS && (!has_stencil || swizzle(stencil) == DEPTH_BLOCKS);
    if device_format(depth & 3, has_stencil).is_none() || !blocks {
        return refuse(format!(
            "a depth and stencil surface: context registers {DEPTH_INFO:#x} and \
             {STENCIL_INFO:#x} are {depth:#x} and {stencil:#x}"
        ));
    }
    let allowed = VIEW_LEVEL | Z_READ_ONLY | STENCIL_READ_ONLY;
    let view = reader.only(DEPTH_VIEW, allowed, "a depth surface's view")?;
    // A surface of one level draws level 0 whatever the view names (AnyPS5 `State.cpp:495`).
    let levels = (depth >> 16 & 0xf) + 1;
    let level = if levels == 1 { 0 } else { view >> 26 & 0xf };
    let base = |index| reader.address(DEPTH_BASES + index, DEPTH_BASES_HIGH + index);
    let bases = [base(0)?, base(1)?, base(2)?, base(3)?];
    let [address, mut stencil, ..] = bases;
    let placed = |base: u64| base != 0 && base.is_multiple_of(BLOCK_BYTES);
    // Without a stencil plane, its bases name nothing, and a plane the view makes read-only is
    // never written, so its write base (0 in GTA VI's draws, p26diag) names nothing either
    // (AnyPS5 `State.cpp:617,1290`: a plane is written elsewhere only if it is not read-only).
    let z_same = view & Z_READ_ONLY != 0 || bases[2] == address;
    let s_same = !has_stencil || view & STENCIL_READ_ONLY != 0 || bases[3] == stencil;
    let same = z_same && s_same;
    if !same || !placed(address) || (has_stencil && !placed(stencil)) {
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
    if !has_stencil {
        stencil = 0;
    }
    let size = reader.only(DEPTH_SIZE, 0x3fff_3fff, "a depth surface's size")?;
    let layout = Layout {
        width: (size & 0x3fff) + 1,
        height: (size >> 16 & 0x3fff) + 1,
        swizzle: DEPTH_BLOCKS,
        format: Format::Depth(depth & 3),
        htile,
        stencil,
        levels,
        level,
    };
    layout.check_levels()?;
    Ok(Target { address, layout })
}
