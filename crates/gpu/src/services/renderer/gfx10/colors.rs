//! Which colour targets a draw writes, through which of the pixel program's exports. gfx10
//! compacts the exports: export N goes to the Nth slot whose `CB_SHADER_MASK` nibble is set,
//! and `SPI_SHADER_COL_FORMAT` gives each export's format by N. A slot is written where its
//! nibble of the target mask and of the shader mask and its export's format are all set, and
//! colour control isn't off (mode 0). Each written slot has its own target (`color.rs`) and its
//! own blend control (`CB_BLEND0_CONTROL` + the slot) and writes the channels both masks set
//! (the device's write mask). A slot written in only some channels with its components swapped,
//! two slots with one target and an export the program doesn't make are refused by name.
//!
//! reference-matched: AnyPS5 `Graphics/src/State.cpp:1749-1768` (`ColorExportSlots`,
//! `ColorExportCount`), `:1931-1970` (the written slots and their export index), `:1944-1945`
//! (mode 0 writes no colour).

use super::color::{self, SLOT_STRIDE};
use super::depth_surface::{STENCIL_READ_ONLY, Z_READ_ONLY};
use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::model::gfx10::surfaces::Target;
use crate::model::pipeline_state::{Blend, blend_equation};
use crate::services::renderer::request::{ColorSpec, TargetSpec};

/// The colour slots (MRT 0-7).
pub(super) const SLOTS: usize = 8;
const ALL_CHANNELS: u32 = 0xf;
/// `CB_COLOR0_INFO`'s component order (bits 11-12) in which channel N of the export is
/// channel N of the target, so a mask's bit N is the device's channel N (AnyPS5
/// `State.cpp:2121-2124` maps each bit through the order's swap).
const STANDARD_ORDER: u32 = 0;
/// Normal rendering, with the operation that copies the source.
const NORMAL: u32 = 0x00cc_0010;

/// A colour output: export `index` of the pixel program, written to the target in `slot`.
pub(super) struct Output {
    pub index: u32,
    pub slot: usize,
    pub spec: TargetSpec,
    pub target: Target,
    pub blend: Blend,
}

/// The nibble of `word` for `index`.
fn nibble(word: u32, index: usize) -> u32 {
    word >> (4 * index) & 0xf
}

/// The draw's colour outputs, in export order; none when it writes no colour.
pub(super) fn outputs(reader: Reader<'_>) -> Result<Vec<Output>, Error> {
    let (targets, shader) = (reader.get(TARGET_MASK)?, reader.get(SHADER_MASK)?);
    let exported = (0..SLOTS).filter(|slot| nibble(shader, *slot) != 0);
    let written: Vec<(usize, usize)> = exported
        .enumerate()
        .filter(|(_, slot)| nibble(targets, *slot) != 0)
        .collect();
    if written.is_empty() || reader.get(COLOR_CONTROL)? >> 4 & 7 == 0 {
        return Ok(Vec::new());
    }
    reader.equals(COLOR_CONTROL, NORMAL, "colour control")?;
    let formats = reader.get(COLOR_EXPORT_FORMAT)?;
    let mut outputs: Vec<Output> = Vec::new();
    for (index, slot) in written {
        if nibble(formats, index) == 0 {
            continue;
        }
        let mask = nibble(targets, slot) & nibble(shader, slot);
        let order = reader.get(register(COLOR_INFO, slot))? >> 11 & 3;
        if mask != ALL_CHANNELS && order != STANDARD_ORDER {
            return refuse(format!(
                "a draw that writes the colour channels {mask:#x} of slot {slot} (context \
                 registers {TARGET_MASK:#x} and {SHADER_MASK:#x}) of a target in component \
                 order {order}"
            ));
        }
        let (spec, target) = color::target(reader, slot)?;
        if let Some(other) = outputs
            .iter()
            .find(|it| it.target.address == target.address)
        {
            return refuse(format!(
                "colour slots {} and {slot} with one target at {:#x}",
                other.slot, target.address
            ));
        }
        let blend = blend(reader, slot, mask)?;
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        outputs.push(Output {
            index,
            slot,
            spec,
            target,
            blend,
        });
    }
    Ok(outputs)
}

/// The blending of `slot`, writing the channels of `mask`. The factors of an equation that is
/// off aren't read.
fn blend(reader: Reader<'_>, slot: usize, mask: u32) -> Result<Blend, Error> {
    let mut blend = blend_equation(reader.get(BLEND_CONTROL + slot)?, mask);
    // A target that bypasses blending is written as it is, whatever its blend control says.
    let bypass = reader.get(register(COLOR_INFO, slot))? & color::BLEND_BYPASS != 0;
    blend.enabled &= !bypass;
    if !blend.enabled {
        (blend.color, blend.alpha) = ((1, 0, 0), (1, 0, 0));
    }
    Ok(blend)
}

/// How many layers the views of the draw's targets have (the colour targets', or else the
/// depth target's). More than one needs the device's `shaderOutputLayer`, which isn't on.
pub(super) fn layers(reader: Reader<'_>, outputs: &[Output]) -> Result<u32, Error> {
    let views = outputs.iter().map(|it| register(COLOR_VIEW, it.slot));
    let mut views: Vec<usize> = views.collect();
    if views.is_empty() {
        views.push(DEPTH_VIEW);
    }
    for register in views {
        // The depth view's bits 24 and 25 are its read-only flags (`depth_surface.rs`).
        let flags = Z_READ_ONLY | STENCIL_READ_ONLY;
        let view = reader.get(register)?;
        let layers = color::layers(if register == DEPTH_VIEW {
            view & !flags
        } else {
            view
        });
        if layers != 1 {
            let text = format!("a view of {layers} layers (context register {register:#x})");
            return refuse(text);
        }
    }
    Ok(1)
}

/// The request's colour outputs, each starting as `starts` (by target address) says.
pub(super) fn specs(
    outputs: &[Output],
    starts: &[(u64, [f32; 4])],
) -> Result<Vec<ColorSpec>, Error> {
    let spec = |output: &Output| {
        let mut spec = ColorSpec::new(output.index, output.spec, output.blend)?;
        let start = starts.iter().find(|(at, _)| *at == output.target.address);
        spec.start = start.map(|(_, colour)| *colour);
        Ok(spec)
    };
    outputs.iter().map(spec).collect()
}

/// A colour register of `slot`: slot 0's `register`, in the block of colour registers.
pub(super) fn register(register: usize, slot: usize) -> usize {
    register + SLOT_STRIDE * slot
}

/// The export indices the pixel program makes must include every output's: a written target
/// the program exports nothing to would get no values.
pub(super) fn exported(outputs: &[Output], exports: &[u32]) -> Result<(), Error> {
    match outputs.iter().find(|it| !exports.contains(&it.index)) {
        None => Ok(()),
        Some(output) => refuse(format!(
            "colour slot {} is written through export {}, which the pixel program doesn't make \
             (it exports {exports:?})",
            output.slot, output.index
        )),
    }
}

#[cfg(test)]
#[path = "tests/colors.rs"]
mod tests;
