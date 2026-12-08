//! What a draw renders into: colour target 0, the depth target with its stencil plane, the
//! area both cover, and the depth and stencil tests as far as the targets allow them.

use ash::vk;

use super::request::{DepthSpec, TargetSpec};
use super::{formats, stencil};
use crate::constants::registers::*;
use crate::model::descriptors::depth_target;
use crate::model::pipeline_state::{self, DepthTest};
use crate::model::{Error, Registers, draw_state, stencil_state};

pub(super) struct Targets {
    pub color: Option<TargetSpec>,
    pub depth: Option<DepthSpec>,
    pub extent: vk::Extent2D,
    pub depth_test: DepthTest,
    pub stencil: Option<(vk::StencilOpState, vk::StencilOpState)>,
}

fn refuse<T>(what: impl Into<String>) -> Result<T, Error> {
    Err(Error::Unsupported(what.into()))
}

/// Colour target 0, or `None` when colour output is off or no target is bound (a draw into
/// depth and stencil only).
fn color(registers: &Registers) -> Result<Option<TargetSpec>, Error> {
    match registers.get(COLOR_CONTROL) >> 4 & 7 {
        0 => return Ok(None),
        1 => {}
        mode => return refuse(format!("colour control mode {mode}")),
    }
    if (1..COLOR_TARGETS).any(|index| draw_state::color_target(registers, index).is_some()) {
        return refuse("more than one colour target");
    }
    let Some(target) = draw_state::color_target(registers, 0) else {
        return Ok(None);
    };
    Ok(Some(TargetSpec {
        address: target.address,
        width: target.pitch,
        height: target.height,
        format: super::color_order::format(&target)?,
        levels: 1,
        level: 0,
    }))
}

/// The draw's targets; `None` when it has none (nothing would be written anywhere).
pub(super) fn targets(registers: &Registers) -> Result<Option<Targets>, Error> {
    let color = color(registers)?;
    let mut depth_test = pipeline_state::depth_test(registers);
    let mut stencil = stencil_state::stencil(registers);
    let mut depth = None;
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
                },
                clear: target.clear,
                stencil_clear: target.stencil_clear.filter(|_| target.stencil),
            });
        }
        // Without a depth target both tests pass and nothing is written.
        _ => (depth_test.test, depth_test.write, stencil) = (false, false, None),
    }
    let sizes = [color, depth.map(|depth| depth.target)];
    let mut sizes = sizes.iter().flatten().map(|spec| (spec.width, spec.height));
    let Some(first) = sizes.next() else {
        return Ok(None);
    };
    let (width, height) = sizes.fold(first, |area, size| (area.0.min(size.0), area.1.min(size.1)));
    Ok(Some(Targets {
        color,
        depth,
        extent: vk::Extent2D { width, height },
        depth_test,
        stencil: stencil.as_ref().map(stencil::state).transpose()?,
    }))
}
