//! A draw's colour target: target 0, 8-bit RGBA or BGRA unorm, four 16-bit floats (RGBA), or
//! one 8-bit unorm channel (`formats::color`), one level, one layer and one sample, in linear rows or 64 KiB colour
//! blocks. Nothing reads the memory, so
//! the swizzle mode only says which target it is.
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
const FORMAT_8: u32 = 1;
const FORMAT_16_16_16_16: u32 = 12;
const FLOAT: u32 = 7;
/// `CB_COLOR0_INFO` bit 18, how unorm values round; nothing for 16-bit floats.
const ROUND_MODE: u32 = 1 << 18;
const TYPE_2D: u32 = 1;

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
    // `ROUND_MODE` changes only unorm rounding and packed floats (AnyPS5 `State.cpp:2616`).
    let float = reader.get(COLOR_INFO)? >> 8 & 7 == FLOAT;
    let bits = INFO_BITS | if float { ROUND_MODE } else { 0 };
    let info = reader.only(COLOR_INFO, bits, "a colour target's format")?;
    let (data, number, order) = (info >> 2 & 0x1f, info >> 8 & 7, info >> 11 & 3);
    let known = match (data, number) {
        (FORMAT_8_8_8_8, 0) => order <= 1,
        // Four 16-bit floats, without DCC (its keys' size is for four-byte texels).
        (FORMAT_16_16_16_16, FLOAT) => info & DCC == 0 && order == 0,
        // One channel: no DCC (its keys' size is for four-byte texels), in `formats::color`'s
        // orders.
        (FORMAT_8, 0) => info & DCC == 0 && (order == 0 || order == 3),
        _ => false,
    };
    if !known {
        return refuse(format!(
            "a colour target of format {data}, number type {number} and order {order}: \
             context register {COLOR_INFO:#x} is {info:#x}"
        ));
    }
    reader.equals(COLOR_VIEW, 0, "a colour target's view")?;
    reader.equals(COLOR_ATTRIBUTES, 0, "a colour target's attributes")?;
    let size = reader.only(COLOR_SIZE, 0x0fff_ffff, "a colour target with levels")?;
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
    };
    Ok(Some((spec, Target { address, layout })))
}
