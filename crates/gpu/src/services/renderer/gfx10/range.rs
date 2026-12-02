//! The depths a draw's viewport gives on the device, and what they are clamped to.
//!
//! **The console clamps every pixel's depth to ZMIN and ZMAX, which must be 0 and 1 here
//! (`fixed`). The device clamps it to the viewport's own range, unless it is given another.**
//! So they agree when that range is from 0 to 1, or a part of it. reference-matched: rps5e
//! `pipeline/state.rs:1067-1079` and AnyPS5 `Graphics/src/State.cpp:2036-2056`. Bit 16 of
//! `DB_RENDER_OVERRIDE` (`0x003`) turns the console's clamp off (rps5e `:1073`). That register
//! isn't a known one, so a draw that changes it is refused.
//!
//! **One other range is used: -1 to 1, from a clip space of -w to w.** There, the device's
//! depth is z/w, with nothing added: Vulkan's `negativeOneToOne` gives
//! `(max - min) / 2 * z/w + (max + min) / 2`. Any other range would be rounded.
//! - **Depth is clamped to ZMIN and ZMAX themselves** (`VK_EXT_depth_clamp_control`). Vulkan
//!   tests the clamped depth, and writes it ("Depth Clamping and Range Adjustment", "Depth
//!   Comparison" and "Depth Attachment Writes", v1.4.309). So every compare and depth write
//!   gets the console's depth, apart from NaN and rounding. A device without it, or without
//!   `VK_EXT_depth_range_unrestricted`, refuses the draw. It never uses the other clamp.
//! - **The whole surface was cleared** to a depth from 0 to 1 (`depth`), and each draw since
//!   then is clamped to a part of 0 to 1. Only HTILE's rule knows that (`htile`), so a surface
//!   without HTILE is refused. A new image is cleared only where its first draw may draw,
//!   which a smaller colour target limits. The rest could hold any depth, also NaN.
//! - **Clipping is apart from the clamp.** It is on at -w and w (`fixed` refuses every bit that
//!   turns it off), and the pipeline sets it explicitly. Depth bias is refused too.
//! - **A pixel program that reads its depth is refused.** It would get the value from before
//!   the clamp. One that exports depth always is (`programs`, and the decoder has no such
//!   export).
//!
//! A depth write changes HTILE on the console, and never in guest memory here. A later test in
//! the same buffer uses the device's image, which has the depth (`htile`). Everything else
//! that could read HTILE goes through the checked memory (`services/gfx10/checked.rs`).
//!
//! **Open, also for depths from 0 to 1:** what the console does with NaN as a vertex's z, and
//! what Vulkan's clamp makes of it. Also how the console rounds a depth between a triangle's
//! corners. Vulkan doesn't promise that two draws with other state give the same depth
//! ("Invariance Rules"). Nothing is rounded when z is the same at every corner and w is 1
//! (docs/waves/TETRIS.md).

use super::depth::Depth;
use super::htile::Use;
use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;

/// `SPI_PS_INPUT_ENA`: the pixel program gets its position's z.
const READS_DEPTH: u32 = 1 << 10;

/// The viewport's depths on the device, for the title's `near` and `far`, and the bits of the
/// clamp's own range, when it isn't the viewport's. `symmetric` says clip space is from -w to
/// w, and `unrestricted` that the device takes any depths and a clamp of its own.
pub(super) fn range(
    reader: Reader<'_>,
    [near, far]: [f32; 2],
    depth: Option<&Depth>,
    (symmetric, unrestricted): (bool, bool),
) -> Result<([f32; 2], Option<[u32; 2]>), Error> {
    // Without a depth surface, the range is only held to what every device takes.
    let Some(depth) = depth else {
        return Ok(([near, far].map(|value| value.clamp(0.0, 1.0)), None));
    };
    if let Some(value) = depth.clear {
        return Ok(([value, value], None));
    }
    let within = |value: f32| (0.0..=1.0).contains(&value);
    if within(near) && within(far) {
        return Ok(([near, far], None));
    }
    let what = format!("a depth test with depths from {near} to {far}");
    if !symmetric || [near, far] != [-1.0, 1.0] {
        return refuse(format!(
            "{what}: context register {CLIP_CONTROL:#x} is {:#x}",
            reader.get(CLIP_CONTROL)?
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
            "{what}, on a device without both VK_EXT_depth_range_unrestricted and \
             VK_EXT_depth_clamp_control"
        ));
    }
    let clamp = [reader.get(VIEWPORT_DEPTH)?, reader.get(VIEWPORT_DEPTH + 1)?];
    Ok(([near, far], Some(clamp)))
}
