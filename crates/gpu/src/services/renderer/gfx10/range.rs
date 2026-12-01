//! The depths a draw's viewport gives on the device.
//!
//! **The console clamps every pixel's depth to ZMIN and ZMAX, which must be 0 and 1 here
//! (`fixed`). The device clamps it to the viewport's own range.** So they agree only when that
//! range is from 0 to 1, or a part of it. reference-matched: rps5e `pipeline/state.rs:1067-1079`
//! and AnyPS5 `Graphics/src/State.cpp:2036-2056`.
//!
//! **One other range is used: -1 to 1, from a clip space of -w to w.** There, the device's
//! depth is z/w, with nothing added: Vulkan's `negativeOneToOne` gives
//! `(max - min) / 2 * z/w + (max + min) / 2`. A negative depth isn't clamped to 0, as it is on
//! the console. That changes no result when all of this holds:
//! - **The test is less or equal.** The surface holds only depths from 0 to 1, so a negative
//!   depth passes, and so does the 0 that the console makes of it. Other depths are the same.
//! - **It doesn't write depth,** so no negative depth is stored.
//! - **The surface holds only its last full clear,** which `depth` keeps from 0 to 1. Another
//!   draw could have written NaN, because Vulkan doesn't say what its clamp makes of that. Full
//!   clears are only known for a surface with HTILE (`htile`).
//! - **No program sees the depth.** One that exports depth is always refused (`programs`, and
//!   the decoder, which has no such export). One that reads it is refused here.
//!
//! Clipping at -w and w is always on (`fixed` refuses every bit that turns it off), and so is
//! the device's, which the pipeline sets apart from its clamp. Depth bias is refused too.
//!
//! **Open:** how the console rounds a depth between a triangle's corners, and what it does with
//! a vertex that has NaN as its z (docs/waves/TETRIS.md).

use super::depth::Depth;
use super::htile::Use;
use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;

const LESS_OR_EQUAL: u32 = 3;
/// `SPI_PS_INPUT_ENA`: the pixel program gets its position's z.
const READS_DEPTH: u32 = 1 << 10;

/// The viewport's depths on the device, for the title's `near` and `far`. `symmetric` says
/// clip space is from -w to w, and `unrestricted` that the device takes any range.
pub(super) fn range(
    reader: Reader<'_>,
    [near, far]: [f32; 2],
    depth: Option<&Depth>,
    (symmetric, unrestricted): (bool, bool),
) -> Result<[f32; 2], Error> {
    // Without a depth surface, the range is only held to what every device takes.
    let Some(depth) = depth else {
        return Ok([near, far].map(|value| value.clamp(0.0, 1.0)));
    };
    if let Some(value) = depth.clear {
        return Ok([value, value]);
    }
    let within = |value: f32| (0.0..=1.0).contains(&value);
    if within(near) && within(far) {
        return Ok([near, far]);
    }
    let what = format!("a depth test with depths from {near} to {far}");
    let test = &depth.test;
    if !symmetric || [near, far] != [-1.0, 1.0] || test.write || test.compare != LESS_OR_EQUAL {
        return refuse(format!(
            "{what}: context registers {CLIP_CONTROL:#x} and {DEPTH_CONTROL:#x} are {:#x} and \
             {:#x}",
            reader.get(CLIP_CONTROL)?,
            reader.get(DEPTH_CONTROL)?
        ));
    }
    if !matches!(depth.htile, Some(Use::Tests(_))) {
        return refuse(format!(
            "{what}, on a surface without HTILE, whose full clears aren't known"
        ));
    }
    let inputs = reader.get(INPUT_ENABLE)?;
    if inputs & READS_DEPTH != 0 {
        return refuse(format!(
            "{what}, and a pixel program that reads its depth: context register \
             {INPUT_ENABLE:#x} is {inputs:#x}"
        ));
    }
    if !unrestricted {
        return refuse(format!(
            "{what}, on a device without VK_EXT_depth_range_unrestricted"
        ));
    }
    Ok([near, far])
}
