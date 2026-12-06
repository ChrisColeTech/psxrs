//! A draw's colour target: target 0, of any format the device has (`formats::color`), one
//! layer and one sample, in linear rows or 64 KiB colour blocks; in blocks it may hold levels,
//! one of which is drawn (`surfaces/levels.rs`). Nothing reads the memory, so the swizzle mode
//! only says which target it is.
//!
//! reference-matched: rps5e `ps5gpu/src/render/mod.rs:1172-1272` (`resolve_color_target`) and
//! AnyPS5 `Graphics/src/State.cpp:2595-2660` (`DecodeColorBuffer`). Both: a channel is written
//! when the target mask and the shader mask both have it; the format in bits 2-6 of the info
//! word, number type in 8-10, component order in 11-12, blend clamp in 15; height, width and
//! levels in the size word; depth, swizzle mode and type in the surface word. That word's
//! other fields are about compression data and the resource level, which no reference reads
//! for an uncompressed target.

use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::model::draw_state::ColorTarget;
use crate::model::gfx10::surfaces::{BLOCK_BYTES, COLOR_BLOCKS, Format, LINEAR, Layout, Target};
use crate::services::renderer::formats;
use crate::services::renderer::request::TargetSpec;

const ALL_CHANNELS: u32 = 0xf;
/// Normal rendering, with the operation that copies the source.
const NORMAL: u32 = 0x00cc_0010;
/// Format, number type, component order, blend clamp and DCC. The clamp is what unorm does.
const INFO_BITS: u32 = 0x1000_9f7c;
/// Delta colour compression: the target has keys at `COLOR_DCC_BASE` (rps5e
/// `render/mod.rs:1258`). The device's image holds the texels, so the keys are only memory the
/// target covers.
const DCC: u32 = 1 << 28;
const FORMAT_8_8_8_8: u32 = 10;
/// 10_11_11, the packed float format.
const PACKED_FLOAT: u32 = 6;
const FLOAT: u32 = 7;
/// `CB_COLOR0_INFO` bit 15: blending clamps to the format's range.
const CLAMP: u32 = 1 << 15;
/// `CB_COLOR0_INFO` bit 18, how unorm values round and packed floats truncate.
const ROUND_MODE: u32 = 1 << 18;
const TYPE_2D: u32 = 1;
/// `CB_COLOR0_VIEW` bits 26-29: the level drawn into (`MIP_LEVEL`).
const VIEW_LEVEL: u32 = 0xf << 26;
/// `CB_COLOR0_ATTRIB3` bit 30: the DCC keys are laid out per level (AnyPS5 `State.cpp:2788`).
const DCC_PIPE_ALIGNED: u32 = 1 << 30;

/// The channels of every target that the draw writes, four bits each.
pub(super) fn written(reader: Reader<'_>) -> Result<u32, Error> {
    Ok(reader.get(TARGET_MASK)? & reader.get(SHADER_MASK)?)
}

/// How many layers a view's word names. The first is in bits 0-12 and the last in 13-25 of a
/// colour view. A depth view has fewer bits for them, in the same places, and `depth.rs`
/// refuses one that isn't 0.
pub(super) fn layers(view: u32) -> u32 {
    let (first, last) = (view & 0x1fff, view >> 13 & 0x1fff);
    last.saturating_sub(first) + 1
}

/// The target and its image, or `None` when no channel is written.
pub(super) fn target(reader: Reader<'_>) -> Result<Option<(TargetSpec, Target)>, Error> {
    match written(reader)? {
        0 => return Ok(None),
        ALL_CHANNELS => {}
        mask => {
            return refuse(format!(
                "a draw that writes the colour channels {mask:#x} (context registers \
                 {TARGET_MASK:#x} and {SHADER_MASK:#x}), not all four of target 0"
            ));
        }
    }
    reader.equals(COLOR_CONTROL, NORMAL, "colour control")?;
    // `ROUND_MODE` changes only unorm rounding and packed floats (AnyPS5 `State.cpp:2616`):
    // nothing for an unpacked float target.
    let raw = reader.get(COLOR_INFO)?;
    let float = raw >> 8 & 7 == FLOAT && raw >> 2 & 0x1f != PACKED_FLOAT;
    let bits = INFO_BITS | if float { ROUND_MODE } else { 0 };
    let info = reader.only(COLOR_INFO, bits, "a colour target's format")?;
    let (data, number, order) = (info >> 2 & 0x1f, info >> 8 & 7, info >> 11 & 3);
    // DCC keys are sized and decoded for 8_8_8_8 texels (`dcc_start.rs`); a normalized target
    // clamps its blending (AnyPS5 `State.cpp:2617`). The format itself is `formats::color`'s.
    let dcc = info & DCC != 0 && data != FORMAT_8_8_8_8;
    let unclamped = info & CLAMP == 0 && matches!(number, 0 | 1 | 6);
    if dcc || unclamped {
        let what = if dcc { "with DCC" } else { "unclamped" };
        return refuse(format!(
            "a colour target of format {data}, number type {number} and order {order}, {what}: \
             context register {COLOR_INFO:#x} is {info:#x}"
        ));
    }
    // The level drawn into is in bits 26-29 of the view; its slices must be 0.
    let view = reader.only(COLOR_VIEW, VIEW_LEVEL, "a colour target's view")?;
    reader.equals(COLOR_ATTRIBUTES, 0, "a colour target's attributes")?;
    let size = reader.get(COLOR_SIZE)?;
    let surface = reader.get(COLOR_SURFACE)?;
    let (depth, swizzle) = (surface & 0x1fff, surface >> 14 & 0x1f);
    if surface >> 24 & 3 != TYPE_2D || depth != 0 || ![LINEAR, COLOR_BLOCKS].contains(&swizzle) {
        return refuse(format!(
            "a colour target's surface: context register {COLOR_SURFACE:#x} is {surface:#x}"
        ));
    }
    let address = reader.address(COLOR_BASE, COLOR_BASE_HIGH)?;
    let placed = swizzle == LINEAR || address.is_multiple_of(BLOCK_BYTES);
    if address == 0 || !placed {
        return refuse(format!(
            "a colour target at {address:#x} with swizzle mode {swizzle}"
        ));
    }
    let dcc = match info & DCC {
        0 => 0,
        _ => reader.address(COLOR_DCC_BASE, COLOR_DCC_BASE_HIGH)?,
    };
    if info & DCC != 0 && (swizzle != COLOR_BLOCKS || dcc == 0) {
        return refuse(format!(
            "a colour target with DCC (context register {COLOR_INFO:#x} is {info:#x}), its keys \
             at {dcc:#x}, in swizzle mode {swizzle}"
        ));
    }
    let (levels, level) = ((size >> 28) + 1, view >> 26 & 0xf);
    if info & DCC != 0 && levels > 1 && surface & DCC_PIPE_ALIGNED == 0 {
        return refuse(format!(
            "a colour target of {levels} levels with DCC keys not pipe aligned: context register \
             {COLOR_SURFACE:#x} is {surface:#x}"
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
    Ok(Some((spec, Target { address, layout })))
}

#[cfg(test)]
#[path = "tests/target_levels.rs"]
mod tests;
