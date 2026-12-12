//! What a draw renders into: its colour targets, the depth target with its stencil plane, the
//! area they all cover, and the depth and stencil tests as far as the targets allow them.

use ash::vk;

use super::request::{DepthSpec, TargetSpec};
use super::{formats, stencil};
use crate::constants::registers::*;
use crate::model::descriptors::depth_target;
use crate::model::pipeline_state::{self, DepthTest};
use crate::model::{Error, Registers, draw_state, stencil_state};

pub(super) struct Targets {
    /// Each colour target with its export index (0 to 7): the pixel program's export of that
    /// index writes it.
    pub colors: Vec<(u32, TargetSpec)>,
    pub depth: Option<DepthSpec>,
    pub extent: vk::Extent2D,
    pub depth_test: DepthTest,
    pub stencil: Option<(vk::StencilOpState, vk::StencilOpState)>,
}

fn refuse<T>(what: impl Into<String>) -> Result<T, Error> {
    Err(Error::Unsupported(what.into()))
}

/// Every bound colour target, by its index, or none when colour output is off (a draw into
/// depth and stencil only).
pub(super) fn colors(registers: &Registers) -> Result<Vec<(u32, TargetSpec)>, Error> {
    match registers.get(COLOR_CONTROL) >> 4 & 7 {
        0 => return Ok(Vec::new()),
        1 => {}
        mode => return refuse(format!("colour control mode {mode}")),
    }
    let mut colors = Vec::new();
    for index in 0..COLOR_TARGETS {
        let Some(target) = draw_state::color_target(registers, index) else {
            continue;
        };
        // `CB_COLOR0_VIEW`: slice start (11 bits) and last slice (11 bits). A general linear
        // target has one layer and uses the start's low bits as its address.
        let base = COLOR_0_BASE + index * COLOR_TARGET_STRIDE;
        let (view, info) = (registers.get(base + 3), registers.get(base + 4));
        let linear = info & 1 << 7 != 0;
        let layer = if linear { 0 } else { view & 0x7ff };
        let layers = if linear { 1 } else { (view >> 13 & 0x7ff) + 1 };
        colors.push((
            index,
            TargetSpec {
                address: target.address,
                width: target.pitch,
                height: target.height,
                format: super::color_order::format(&target)?,
                levels: 1,
                level: 0,
                layers,
                layer,
            },
        ));
    }
    Ok(colors)
}

/// The draw's targets; `None` when it has none (nothing would be written anywhere).
pub(super) fn targets(registers: &Registers) -> Result<Option<Targets>, Error> {
    let colors = colors(registers)?;
    let mut depth_test = pipeline_state::depth_test(registers);
    let mut stencil = stencil_state::stencil(registers);
    let mut depth = None;
    super::wave_tsharps::planes(registers);
    match depth_target(registers) {
        Some(target)
            if depth_test.test
                || depth_test.write
                || stencil.is_some()
                || target.clear.is_some()
                || target.stencil_clear.is_some() =>
        {
            let format = match (formats::depth(target.format)?, target.stencil) {
                (format, false) => format,
                (vk::Format::D32_SFLOAT, true) => vk::Format::D32_SFLOAT_S8_UINT,
                (format, true) => return refuse(format!("{format:?} with a stencil plane")),
            };
            if !target.stencil {
                // Without a stencil plane the stencil test passes and writes nothing.
                stencil = None;
            }
            if target.clear.is_some() {
                // The draw writes the clear value, not its own depth: the device clears the
                // draw's scissor rectangle first and the draw leaves depth alone.
                (depth_test.test, depth_test.write) = (false, false);
            }
            depth = Some(DepthSpec {
                target: TargetSpec {
                    address: target.address,
                    width: target.pitch,
                    height: target.height,
                    format,
                    levels: 1,
                    level: 0,
                    layers: 1,
                    layer: 0,
                },
                clear: target.clear,
                stencil_clear: target.stencil_clear.filter(|_| target.stencil),
                stencil_plane: target.stencil_plane,
            });
        }
        // Without a depth target both tests pass and nothing is written.
        _ => (depth_test.test, depth_test.write, stencil) = (false, false, None),
    }
    let sizes = colors.iter().map(|(_, spec)| (spec.width, spec.height));
    let mut sizes = sizes.chain(depth.iter().map(|it| (it.target.width, it.target.height)));
    let Some(first) = sizes.next() else {
        return Ok(None);
    };
    let (width, height) = sizes.fold(first, |area, size| (area.0.min(size.0), area.1.min(size.1)));
    Ok(Some(Targets {
        colors,
        depth,
        extent: vk::Extent2D { width, height },
        depth_test,
        stencil: stencil.as_ref().map(stencil::state).transpose()?,
    }))
}

#[cfg(test)]
#[path = "tests/mrt.rs"]
mod tests;
