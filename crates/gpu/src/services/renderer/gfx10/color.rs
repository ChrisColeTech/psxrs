//! A colour target in one of the eight slots (MRT 0-7; which a draw writes: `colors.rs`), of
//! any format the device has (`formats::color`), one layer and one sample, in linear rows or
//! 64 KiB colour blocks; in blocks it may hold levels, one of which is drawn
//! (`surfaces/levels.rs`). Nothing reads the memory, so the swizzle mode only says which
//! target it is.
//!
//! reference-matched: rps5e `ps5gpu/src/render/mod.rs:1172-1272` (`resolve_color_target`) and
//! AnyPS5 `Graphics/src/State.cpp:2595-2660` (`DecodeColorBuffer`). Both: the format in bits
//! 2-6 of the info word, number type in 8-10, component order in 11-12, blend clamp in 15;
//! height, width and levels in the size word; depth, swizzle mode and type in the surface word.
//! A slot's registers are slot 0's plus 15 times the slot in the block of colour registers,
//! plus the slot among the high address, size and surface words. The surface word's other
//! fields are about compression data and the resource level, which no reference reads for an
//! uncompressed target.

use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::model::draw_state::ColorTarget;
use crate::model::gfx10::surfaces::{BLOCK_BYTES, COLOR_BLOCKS, Format, LINEAR, Layout, Target};
use crate::services::renderer::formats;
use crate::services::renderer::request::TargetSpec;

/// Format, number type, component order, blend clamp and DCC. The clamp is what unorm does.
const INFO_BITS: u32 = 0x1000_9f7c;
/// Delta colour compression: the target has keys at `COLOR_DCC_BASE` (rps5e
/// `render/mod.rs:1258`). The device's image holds the texels, so the keys are only memory the
/// target covers.
const DCC: u32 = 1 << 28;
const FORMAT_8_8_8_8: u32 = 10;
const FORMAT_16_16: u32 = 5;
const FORMAT_32_32: u32 = 11;
const FLOAT: u32 = 7;
const UINT: u32 = 4;
const SINT: u32 = 5;
/// `CB_COLOR0_INFO` bit 16: the target is not blended.
pub(super) const BLEND_BYPASS: u32 = 1 << 16;
/// `CB_COLOR0_INFO` bit 15: blending clamps to the format's range.
const CLAMP: u32 = 1 << 15;
/// `CB_COLOR0_INFO` bit 18, how unorm values round and packed floats truncate.
const ROUND_MODE: u32 = 1 << 18;
const TYPE_2D: u32 = 1;
/// `CB_COLOR0_VIEW` bits 26-29: the level drawn into (`MIP_LEVEL`).
const VIEW_LEVEL: u32 = 0xf << 26;
/// `CB_COLOR0_ATTRIB3` bit 30: the DCC keys are laid out per level (AnyPS5 `State.cpp:2788`).
const DCC_PIPE_ALIGNED: u32 = 1 << 30;
/// The colour registers of one slot, and of the next.
pub(super) const SLOT_STRIDE: usize = 0xf;

/// How many layers a view's word names. The first is in bits 0-12 and the last in 13-25 of a
/// colour view. A depth view has fewer bits for them, in the same places, and `depth.rs`
/// refuses one that isn't 0.
pub(super) fn layers(view: u32) -> u32 {
    let (first, last) = (view & 0x1fff, view >> 13 & 0x1fff);
    last.saturating_sub(first) + 1
}

/// The target in `slot` and its image.
pub(super) fn target(reader: Reader<'_>, slot: usize) -> Result<(TargetSpec, Target), Error> {
    let block = |register: usize| register + SLOT_STRIDE * slot;
    let (info_register, surface_register) = (block(COLOR_INFO), COLOR_SURFACE + slot);
    // `ROUND_MODE` changes only unorm rounding and packed floats (AnyPS5 `State.cpp:2616`):
    // nothing for an unpacked float target. A packed float (10_11_11) target truncates with it;
    // Vulkan lets the device's conversion to that format round either way, so the device's
    // texel is the console's or one unit in its last place from it. reference-matched: AnyPS5
    // takes it on every format (`State.cpp:2617`). GTA VI's `0x40718` (o13).
    let raw = reader.get(info_register)?;
    // `BLEND_BYPASS` (`colors.rs` turns the target's blending off) is GTA VI's on integer
    // targets (`0x50404`, R8_UINT, p26diag), which the device draws only once the pixel program
    // exports integers (the shader crate's); here it is taken on any target.
    // Rounding is moot for an integer target too (AnyPS5 takes the bit on every format).
    let moot = matches!(raw >> 8 & 7, FLOAT | UINT | SINT);
    let bits = INFO_BITS | BLEND_BYPASS | if moot { ROUND_MODE } else { 0 };
    let info = reader.only(info_register, bits, "a colour target's format")?;
    let (data, number, order) = (info >> 2 & 0x1f, info >> 8 & 7, info >> 11 & 3);
    // DCC keys are sized for four-byte texels and decoded for 8_8_8_8 and 16_16 float ones
    // (`dcc_start.rs`); a normalized target clamps its blending (AnyPS5 `State.cpp:2617`). The
    // format itself is `formats::color`'s. GTA VI's `0x10040714` (p26diag, slot 4).
    let keyed = data == FORMAT_8_8_8_8
        || (data == FORMAT_16_16 && number == FLOAT)
        || (data == FORMAT_32_32 && matches!(number, FLOAT | UINT));
    let dcc = info & DCC != 0 && !keyed;
    let unclamped = info & CLAMP == 0 && matches!(number, 0 | 1 | 6);
    if dcc || unclamped {
        let what = if dcc { "with DCC" } else { "unclamped" };
        return refuse(format!(
            "a colour target of format {data}, number type {number} and order {order}, {what}: \
             context register {info_register:#x} is {info:#x}"
        ));
    }
    // The level drawn into is in bits 26-29 of the view; its slices must be 0.
    let view = reader.only(block(COLOR_VIEW), VIEW_LEVEL, "a colour target's view")?;
    reader.equals(block(COLOR_ATTRIBUTES), 0, "a colour target's attributes")?;
    let size = reader.get(COLOR_SIZE + slot)?;
    let surface = reader.get(surface_register)?;
    let (depth, swizzle) = (surface & 0x1fff, surface >> 14 & 0x1f);
    if surface >> 24 & 3 != TYPE_2D || depth != 0 || ![LINEAR, COLOR_BLOCKS].contains(&swizzle) {
        return refuse(format!(
            "a colour target's surface: context register {surface_register:#x} is {surface:#x}"
        ));
    }
    let address = reader.address(block(COLOR_BASE), COLOR_BASE_HIGH + slot)?;
    let placed = swizzle == LINEAR || address.is_multiple_of(BLOCK_BYTES);
    if address == 0 || !placed {
        return refuse(format!(
            "a colour target at {address:#x} with swizzle mode {swizzle}"
        ));
    }
    let dcc = match info & DCC {
        0 => 0,
        _ => reader.address(block(COLOR_DCC_BASE), COLOR_DCC_BASE_HIGH + slot)?,
    };
    if info & DCC != 0 && (swizzle != COLOR_BLOCKS || dcc == 0) {
        return refuse(format!(
            "a colour target with DCC (context register {info_register:#x} is {info:#x}), its \
             keys at {dcc:#x}, in swizzle mode {swizzle}"
        ));
    }
    let (levels, level) = ((size >> 28) + 1, view >> 26 & 0xf);
    if info & DCC != 0 && levels > 1 && surface & DCC_PIPE_ALIGNED == 0 {
        return refuse(format!(
            "a colour target of {levels} levels with DCC keys not pipe aligned: context register \
             {surface_register:#x} is {surface:#x}"
        ));
    }
    let (width, height) = ((size >> 14 & 0x3fff) + 1, (size & 0x3fff) + 1);
    let format = formats::color(&ColorTarget {
        address,
        pitch: width,
        height,
        format: data,
        number_type: number,
        component_swap: order,
        tile_mode: None,
    })?;
    let spec = TargetSpec {
        address,
        width,
        height,
        format,
        levels,
        level,
        layers: 1,
        layer: 0,
    };
    let format = Format::Color {
        data,
        number,
        order,
    };
    let layout = Layout {
        width,
        height,
        swizzle,
        format,
        htile: dcc,
        stencil: 0,
        levels,
        level,
    };
    layout.check_levels()?;
    Ok((spec, Target { address, layout }))
}

#[cfg(test)]
#[path = "tests/target_levels.rs"]
mod tests;
