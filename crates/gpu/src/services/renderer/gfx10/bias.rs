//! A draw's depth bias (the polygon offset): `PA_SU_SC_MODE_CNTL` bits 11 and 12 turn it on for
//! the front and back faces, and context registers `0x2de` to `0x2e3` hold its format, clamp and
//! each face's scale and offset. The device's bias takes the same three numbers: the slope
//! factor is the scale over 16, the constant factor the offset in the depth format's own units
//! (`0x1e9`, 23 bits of a float depth, is Vulkan's float `r`; `0xf0`, 16 bits of unorm, its unorm
//! one), and the clamp as it is. Faces that are drawn and differ, in the enable bits or the
//! numbers, are refused by name: the device has one bias for a draw. Another bias format is
//! refused too.
//!
//! reference-matched: AnyPS5 `Graphics/src/State.cpp:660-682` (`decodeDepthBias`: the bits
//! `0x800` and `0x1000`, registers `0x2de`-`0x2e3`, the slope divided by 16, format `0x1e9` for
//! 32-bit float depth and `0xf0` for 16-bit, the same registers' defaults when `0x2de` is unset).

use ash::vk;

use super::depth::Depth;
use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::RASTER_CONTROL;
use crate::model::Error;
use crate::model::pipeline_state::Raster;

const FRONT_ON: u32 = 1 << 11;
const BACK_ON: u32 = 1 << 12;
const FORMAT: usize = 0x2de;
const CLAMP: usize = 0x2df;
/// A face's scale, then its offset in the next register.
const FRONT: usize = 0x2e0;
const BACK: usize = 0x2e2;
/// 23 bits of a float depth, and 16 bits of unorm depth.
const FLOAT_BITS: u32 = 0x1e9;
const UNORM_16_BITS: u32 = 0xf0;
/// The scale register's unit: the device's slope factor is the register over this.
const SLOPE_UNIT: f32 = 16.0;

/// Sets `raster`'s bias when the draw tests or writes depth with an offset on a face it draws.
pub(super) fn apply(
    reader: Reader<'_>,
    raster: &mut Raster,
    depth: Option<&Depth>,
) -> Result<(), Error> {
    let mode = reader.get(RASTER_CONTROL)?;
    let faces = (
        !raster.cull_front && mode & FRONT_ON != 0,
        !raster.cull_back && mode & BACK_ON != 0,
    );
    let (Some(depth), (front, back)) = (depth, faces) else {
        return Ok(());
    };
    if (!front && !back) || depth.clear.is_some() {
        return Ok(());
    }
    let numbers = |first: usize| -> Result<(u32, u32), Error> {
        Ok((reader.get(first)?, reader.get(first + 1)?))
    };
    let (front_numbers, back_numbers) = (numbers(FRONT)?, numbers(BACK)?);
    let drawn = (!raster.cull_front, !raster.cull_back);
    if drawn == (true, true) && (front != back || front_numbers != back_numbers) {
        return refuse(format!(
            "a different depth bias on the two faces: context register {RASTER_CONTROL:#x} is \
             {mode:#x}, registers {FRONT:#x}-{:#x} hold {front_numbers:x?} and {back_numbers:x?}",
            BACK + 1
        ));
    }
    let (scale, offset) = if front { front_numbers } else { back_numbers };
    let d16 = matches!(
        depth.spec.target.format,
        vk::Format::D16_UNORM | vk::Format::D16_UNORM_S8_UINT
    );
    let wanted = if d16 { UNORM_16_BITS } else { FLOAT_BITS };
    let format = reader.0.context(FORMAT).unwrap_or(wanted);
    if format != wanted {
        return refuse(format!(
            "a depth bias in units other than the depth format's: context register {FORMAT:#x} \
             is {format:#x}, not {wanted:#x}"
        ));
    }
    let clamp = reader.float(CLAMP)?;
    let (slope, constant) = (f32::from_bits(scale) / SLOPE_UNIT, f32::from_bits(offset));
    if ![slope, constant, clamp].iter().all(|it| it.is_finite()) {
        return refuse(format!(
            "a depth bias of scale {scale:#x}, offset {offset:#x} and clamp {clamp} that is not \
             finite"
        ));
    }
    raster.depth_bias = Some([constant.to_bits(), clamp.to_bits(), slope.to_bits()]);
    Ok(())
}

#[cfg(test)]
#[path = "tests/bias.rs"]
mod tests;
