//! Blending into a target of two 32-bit floats. The equation stays in the register's
//! numbers, so the pipeline key has whatever this changes.
//!
//! reference-matched, not console-sourced: the target is blended on the device when blending
//! is on and not bypassed (shadPS4Plus `renderer_vulkan/vk_pipeline_cache.cpp:387`, PS4Recomp
//! `pkg/runtime/modules/libSceGnmDriver/ps4_gnm_resources.mm:2330`). When the shader mask
//! leaves alpha out, the hardware blends with a source alpha of 1 (one source: shadPS4Plus
//! `renderer_vulkan/vk_graphics_pipeline.cpp:329-349`; PS4Recomp's `ps4_gnm_resources.mm:2344`
//! cites it). A blend that then writes the source as it is is drawn without the device's
//! blending, whether or not the console blends floats.
//!
//! **Open:** how the console rounds a 32-bit float blend, and what it does with NaN, infinity
//! and 0 times infinity. The device's blend is what is drawn. The target has no alpha, and
//! nothing shows what the console uses for it, so a factor that reads it is refused.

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
/// The target's alpha and one minus it, and the saturated source alpha, which reads it.
const TARGET_ALPHA: [u32; 3] = [6, 7, 10];
/// Min and max, which ignore the factors on the device.
const IGNORING: [u32; 2] = [2, 3];
/// Source times one plus target times zero: the source as it is.
const SOURCE: (u32, u32, u32) = (ONE, ADD, ZERO);
/// The shader mask's alpha.
const ALPHA: u32 = 0b1000;

/// Whether the draw blends: blending is on, not bypassed, and it writes a channel.
fn blends(registers: &Registers) -> bool {
    let bypassed = registers.get(COLOR_0_BASE + 4) & COLOR_INFO_BLEND_BYPASS != 0;
    let enabled = pipeline_state::blend(registers, 0).enabled;
    enabled && !bypassed && drawn::written(registers) != 0
}

fn masked(registers: &Registers) -> bool {
    registers.get(COLOR_SHADER_MASK) & ALPHA == 0
}

/// Whether the blend reads the alpha the program exports: a colour factor is the source's
/// alpha, and the shader mask passes alpha on.
pub(super) fn reads_alpha(registers: &Registers) -> bool {
    let (source, _, target) = pipeline_state::blend(registers, 0).color;
    let alpha = [source, target].contains(&SOURCE_ALPHA)
        || [source, target].contains(&ONE_MINUS_SOURCE_ALPHA);
    blends(registers) && !masked(registers) && alpha
}

/// Target 0's blend at `at`, as the device draws it: off when it changes nothing, is
/// bypassed, or writes the source as it is; on otherwise, with a masked alpha as 1.
pub(in crate::services::renderer) fn equation(
    registers: &Registers,
    at: u64,
) -> Result<Blend, Error> {
    let mut blend = pipeline_state::blend(registers, 0);
    if !blends(registers) {
        blend.enabled = false;
        return Ok(blend);
    }
    let control = registers.get(BLEND_CONTROL_0);
    let masked = masked(registers);
    let as_one = |(source, function, target): (u32, u32, u32)| {
        let factor = |factor: u32| match (factor, masked) {
            (SOURCE_ALPHA, true) => ONE,
            (ONE_MINUS_SOURCE_ALPHA, true) => ZERO,
            (other, _) => other,
        };
        (factor(source), function, factor(target))
    };
    (blend.color, blend.alpha) = (as_one(blend.color), as_one(blend.alpha));
    if (blend.color, blend.alpha) == (SOURCE, SOURCE) {
        blend.enabled = false;
        return Ok(blend);
    }
    for (source, function, target) in [blend.color, blend.alpha] {
        if let Some(factor) = [source, target].iter().find(|it| TARGET_ALPHA.contains(it)) {
            let what = format!("a blend factor ({factor}) of the target's alpha ({control:#x})");
            return refuse(&what, at);
        }
        if IGNORING.contains(&function) && (source, target) != (ONE, ONE) {
            let what = format!("min or max with factors other than one ({control:#x})");
            return refuse(&what, at);
        }
    }
    Ok(blend)
}

#[cfg(test)]
#[path = "../tests/float_pairs_blend.rs"]
mod tests;
