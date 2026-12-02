//! Blending into a target of two 32-bit floats. Nothing shows whether or how the console
//! blends 32-bit floats, so the only blend drawn is one that writes the source as it is,
//! which needs no answer to that. It is drawn with the device's blending off. Every other
//! blend is refused by name. The equation stays in the register's numbers, so the pipeline
//! key has whatever this changes.
//!
//! reference-matched, one source: when the shader mask leaves alpha out, the hardware blends
//! with a source alpha of 1 (shadPS4Plus `renderer_vulkan/vk_graphics_pipeline.cpp:329-349`;
//! PS4Recomp's `pkg/runtime/modules/libSceGnmDriver/ps4_gnm_resources.mm:2344` says the same,
//! citing it). It is the only fact about the console's blending that this rule uses. A
//! target that bypasses blending isn't blended (shadPS4Plus
//! `renderer_vulkan/vk_pipeline_cache.cpp:387`, PS4Recomp `ps4_gnm_resources.mm:2330`).

use super::{drawn, refuse};
use crate::constants::registers::*;
use crate::model::pipeline_state::{self, Blend};
use crate::model::{Error, Registers};

/// Factor numbers: the source's alpha and one minus it, and what they are when it is 1.
const SOURCE_ALPHA: u32 = 4;
const ONE_MINUS_SOURCE_ALPHA: u32 = 5;
const ONE: u32 = 1;
const ZERO: u32 = 0;
const ADD: u32 = 0;
/// Source times one plus target times zero: the source as it is.
const SOURCE: (u32, u32, u32) = (ONE, ADD, ZERO);
/// The shader mask's alpha.
const ALPHA: u32 = 0b1000;

/// Target 0's blend at `at`, as the device draws it: always off. A blend that isn't the
/// source as it is, once a masked alpha is 1, is refused.
pub(in crate::services::renderer) fn equation(
    registers: &Registers,
    at: u64,
) -> Result<Blend, Error> {
    let mut blend = pipeline_state::blend(registers, 0);
    let bypassed = registers.get(COLOR_0_BASE + 4) & COLOR_INFO_BLEND_BYPASS != 0;
    let blends = blend.enabled && !bypassed && drawn::written(registers) != 0;
    let masked = registers.get(COLOR_SHADER_MASK) & ALPHA == 0;
    let as_one = |(source, function, target): (u32, u32, u32)| {
        let factor = |factor: u32| match (factor, masked) {
            (SOURCE_ALPHA, true) => ONE,
            (ONE_MINUS_SOURCE_ALPHA, true) => ZERO,
            (other, _) => other,
        };
        (factor(source), function, factor(target))
    };
    if blends && (as_one(blend.color), as_one(blend.alpha)) != (SOURCE, SOURCE) {
        let control = registers.get(BLEND_CONTROL_0);
        let what = format!(
            "32-bit float blending, which isn't settled: colour {:?} and alpha {:?} as \
             (source factor, function, target factor), shader mask {:#x} ({control:#x})",
            blend.color,
            blend.alpha,
            registers.get(COLOR_SHADER_MASK) & 0xf
        );
        return refuse(&what, at);
    }
    blend.enabled = false;
    Ok(blend)
}

#[cfg(test)]
#[path = "../tests/float_pairs_blend.rs"]
mod tests;
