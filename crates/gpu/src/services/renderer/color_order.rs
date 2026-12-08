//! A colour target the device has no format for in its component order: four channels in the
//! alternate swap (blue, green, red, alpha in memory) with no blue-first device format at their
//! size. The target is drawn in the device's plain order with the program's channels moved
//! (`shader::ShaderRegisters::color_orders`), so its bytes in memory are the console's; the
//! write mask, which names the program's channels, moves with them.
//! reference-matched: shadPS4 `video_core/amdgpu/swizzle.h:25-54` (`COMP_SWAP_LUT`: the
//! alternate swap of four channels is blue, green, red, alpha), `pixel_format.h:149-155`
//! (`ApplyMask`: the device's mask bit `i` is the console's bit for the channel `i` takes),
//! `regs_color.h:270-274` (a colour buffer's swizzle from its swap and channel count).

use ash::vk;
use shader::{COLOR_IN_ORDER, COLOR_SWAPPED_ORDER};

use super::formats;
use crate::model::draw_state::{self, ColorTarget};
use crate::model::pipeline_state::{self, Blend};
use crate::model::{Error, Registers};

/// The alternate component swap.
const ALTERNATE: u32 = 1;
/// The four-channel data formats with no blue-first device format: 16_16_16_16 and
/// 32_32_32_32.
const WIDE_FOUR: [u32; 2] = [12, 14];

/// Which program channel each of the device format's channels takes for `target`.
pub(super) fn order(target: &ColorTarget) -> [u8; 4] {
    match target.component_swap == ALTERNATE && WIDE_FOUR.contains(&target.format) {
        true => COLOR_SWAPPED_ORDER,
        false => COLOR_IN_ORDER,
    }
}

/// A gfx7 target's device format: a moved order's is its plain order's (`formats::color`).
pub(super) fn format(target: &ColorTarget) -> Result<vk::Format, Error> {
    let plain = ColorTarget {
        component_swap: 0,
        ..*target
    };
    match order(target) == COLOR_IN_ORDER {
        true => formats::color(target),
        false => formats::color(&plain),
    }
}

/// The order of colour target 0, the PS4's one (`targets.rs`); in order when none is bound.
pub(super) fn target_order(registers: &Registers) -> [u8; 4] {
    draw_state::color_target(registers, 0).map_or(COLOR_IN_ORDER, |target| order(&target))
}

/// Target 0's blend equation, its write mask in the device's channel order.
pub(super) fn blend(registers: &Registers) -> Blend {
    ordered(pipeline_state::blend(registers, 0), target_order(registers))
}

/// `blend` with its write mask in the device's channel order.
pub(super) fn ordered(mut blend: Blend, order: [u8; 4]) -> Blend {
    let mask = blend.write_mask;
    let bit = |(index, channel): (usize, &u8)| (mask >> channel & 1) << index;
    blend.write_mask = order.iter().enumerate().map(bit).sum();
    blend
}

#[cfg(test)]
#[path = "tests/color_order.rs"]
mod tests;
