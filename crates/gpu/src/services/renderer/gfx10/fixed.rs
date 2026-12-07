//! A draw's fixed-function state: viewport 0, the scissor, rasterization, blending and the
//! primitive type.
//!
//! reference-matched: rps5e `ps5gpu/src/render/mod.rs:233-250,550-563,1369-1390,1466-1515,
//! 1623-1643` and AnyPS5 `Graphics/src/State.cpp:1778-1806,1905-1930,2033-2068`.
//!
//! **Primitive type 7 is a rectangle list in both** (AnyPS5 gives 17, the PS4's number, the
//! same meaning), and 4 is a triangle list. Neither reference compares the type with
//! `VGT_GS_OUT_PRIM_TYPE`. Here the value the title sets with each type is required (3 with 7,
//! and 2 with 4), so any other pair stops by name. AnyPS5 turns culling off for rectangles
//! (`State.cpp:1924`) and rps5e doesn't. GTA VI's start-up draws rectangle lists with back
//! faces culled; this takes AnyPS5's rule, so they are drawn. With rps5e's, the strip the
//! geometry module makes keeps the winding of the three given vertices (the corner and the
//! two after it in order, then the fourth), so a rectangle would be culled as its triangle.

use super::depth::Depth;
use super::points::{self, POINTS};
use super::range::range;
use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use ash::vk;

use crate::model::Error;
use crate::model::pipeline_state::{Raster, Scissor, Viewport};

const TRIANGLES: u32 = 4;
const STRIP: u32 = 6;
const RECTANGLES: u32 = 7;
/// Every scale and offset is on, and the program's position is divided by its w.
const TRANSFORM: u32 = 0x43f;
/// Clip-space depth from 0 to w.
const DEPTH_FROM_ZERO: u32 = 1 << 19;
/// Clipping off (`CLIP_DISABLE`): what lies outside the viewport is not drawn anyway, so it is
/// depth clipping off.
const NO_CLIPPING: u32 = 1 << 16;
/// Near and far clipping off (`ZCLIP_NEAR_DISABLE`, `ZCLIP_FAR_DISABLE`; GTA VI sets both): the
/// device turns depth clipping off for both planes or neither, so one alone is refused.
const NO_DEPTH_CLIPPING: u32 = 3 << 26;
/// Cull front, cull back and front face, then the two polygon types, which are only used in
/// polygon mode (bits 3 and 4), and the depth bias's enables for the faces (bits 11 and 12,
/// `bias.rs`; bit 13, the bias of lines and points, is refused).
const RASTER_BITS: u32 = 0x7e7 | 0x1800;
/// Polygon mode on (1 in bits 3-4), which GTA VI sets with both types filled triangles (2);
/// keeping primitives together (bit 24) only spreads them over the chip. reference-matched:
/// AnyPS5 `Graphics/src/State.cpp:1916-1921`.
const POLYGON_MODE: u32 = 1 << 3;
const KEEP_TOGETHER: u32 = 1 << 24;
const FILLED_TYPES: u32 = 2 << 5 | 2 << 8;
const CULLING: u32 = 3;
const VIEWPORT_SCISSOR_ON: u32 = 2;
/// The rule that draws in every combination of clip rectangles. Their corners aren't read.
const EVERYWHERE: u32 = 0xffff;
const FILLED: u32 = 2;

/// The draw's topology, and whether its triangles are rectangles. A strip (6, rps5e
/// `render/mod.rs:240-252`) has a list's output primitive (2). Primitive restart
/// (`GE_MULTI_PRIM_IB_RESET_EN`, 0x24b) set at all is refused by `check_known`.
pub(super) fn primitives(
    reader: Reader<'_>,
    count: u32,
) -> Result<(vk::PrimitiveTopology, bool), Error> {
    let primitive = reader.0.user_config(PRIMITIVE);
    let (output, topology, rectangles) = match primitive {
        POINTS => (
            points::output(reader)?,
            vk::PrimitiveTopology::POINT_LIST,
            false,
        ),
        TRIANGLES => (2, vk::PrimitiveTopology::TRIANGLE_LIST, false),
        STRIP => (2, vk::PrimitiveTopology::TRIANGLE_STRIP, false),
        RECTANGLES => (3, vk::PrimitiveTopology::TRIANGLE_LIST, true),
        other => {
            return refuse(format!(
                "primitive type {other} (user-config register {PRIMITIVE:#x})"
            ));
        }
    };
    reader.equals(OUTPUT_PRIMITIVE, output, "the output primitive")?;
    if rectangles && !count.is_multiple_of(3) {
        return refuse(format!("a rectangle list of {count} vertices"));
    }
    Ok((topology, rectangles))
}

/// Whether the draw's primitive type is a point list.
pub(super) fn primitives_are_points(reader: Reader<'_>) -> bool {
    reader.0.user_config(PRIMITIVE) == POINTS
}

pub(super) fn raster(reader: Reader<'_>, rectangles: bool) -> Result<Raster, Error> {
    let allowed = DEPTH_FROM_ZERO | NO_CLIPPING | NO_DEPTH_CLIPPING;
    let clip = reader.only(CLIP_CONTROL, allowed, "clipping")?;
    if !matches!(clip & NO_DEPTH_CLIPPING, 0 | NO_DEPTH_CLIPPING) {
        return refuse(format!(
            "near or far clipping alone: context register {CLIP_CONTROL:#x} is {clip:#x}"
        ));
    }
    let bits = RASTER_BITS | POLYGON_MODE | KEEP_TOGETHER;
    let raster = reader.only(RASTER_CONTROL, bits, "rasterization")?;
    if raster & POLYGON_MODE != 0 && raster & 0x7e0 != FILLED_TYPES {
        return refuse(format!(
            "polygon types other than filled triangles: context register {RASTER_CONTROL:#x} \
             is {raster:#x}"
        ));
    }
    // A rectangle is drawn whatever the culling bits say (AnyPS5's rule).
    let culls = if rectangles { 0 } else { raster & CULLING };
    Ok(Raster {
        cull_front: culls & 1 != 0,
        cull_back: culls & 2 != 0,
        front_clockwise: raster & 4 != 0,
        polygon_mode: FILLED,
        clip_disabled: clip & (NO_CLIPPING | NO_DEPTH_CLIPPING) != 0,
        depth_minus_one_to_one: clip & DEPTH_FROM_ZERO == 0,
        // `viewport` sets it; `bias::apply` sets the bias.
        depth_clamp: None,
        depth_bias: None,
        conservative: super::conservative::on(reader)?,
    })
}

/// The viewport, and `raster`'s depth clamp. `range` says which depths they get.
/// `unrestricted` says the device takes any, and a clamp of its own.
pub(super) fn viewport(
    reader: Reader<'_>,
    raster: &mut Raster,
    depth: Option<&Depth>,
    unrestricted: bool,
) -> Result<Viewport, Error> {
    reader.equals(VIEWPORT_CONTROL, TRANSFORM, "the viewport transform")?;
    reader.equals(VIEWPORT_DEPTH, 0, "the least depth")?;
    reader.equals(VIEWPORT_DEPTH + 1, 1f32.to_bits(), "the greatest depth")?;
    let value = |index| reader.float(VIEWPORT + index);
    let (x, y, z) = (value(0)?, value(2)?, value(4)?);
    let (at_x, at_y, at_z) = (value(1)?, value(3)?, value(5)?);
    let near = match raster.depth_minus_one_to_one {
        true => at_z - z,
        false => at_z,
    };
    let far = at_z + z;
    let finite = [x, y, z, at_x, at_y, at_z].iter().all(|v| v.is_finite());
    if !finite || x <= 0.0 || y == 0.0 {
        return refuse(format!(
            "a viewport of x {at_x} + {x}, y {at_y} + {y}, z {at_z} + {z} (context registers \
             from {VIEWPORT:#x})"
        ));
    }
    let device = (raster.depth_minus_one_to_one, unrestricted);
    let ([min_depth, max_depth], clamp) = range(reader, [near, far], depth, device)?;
    raster.depth_clamp = clamp;
    Ok(Viewport {
        x: at_x - x,
        y: at_y - y,
        width: x * 2.0,
        height: y * 2.0,
        min_depth,
        max_depth,
    })
}

/// What every scissor rectangle and the `width` x `height` targets leave.
pub(super) fn scissor(reader: Reader<'_>, (width, height): (u32, u32)) -> Result<Scissor, Error> {
    reader.equals(WINDOW_OFFSET, 0, "the window offset")?;
    let rule = reader.get(CLIP_RECTANGLE_RULE)?;
    if rule & EVERYWHERE != EVERYWHERE {
        return refuse(format!(
            "clip rectangles: context register {CLIP_RECTANGLE_RULE:#x} is {rule:#x}"
        ));
    }
    let scan = reader.only(SCAN_CONTROL, VIEWPORT_SCISSOR_ON, "scan conversion")?;
    let mut left_top = vec![(0, 0)];
    let mut right_bottom = vec![(width as i32, height as i32)];
    // The screen's corners are signed. In the others, bit 31 says the window offset, which is
    // 0 here, isn't added.
    let mut add = |register: usize, signed: bool| -> Result<(), Error> {
        let corner = |word: u32| match signed {
            true => (i32::from(word as i16), i32::from((word >> 16) as i16)),
            false => ((word & 0x7fff) as i32, (word >> 16 & 0x7fff) as i32),
        };
        left_top.push(corner(reader.get(register)?));
        right_bottom.push(corner(reader.get(register + 1)?));
        Ok(())
    };
    add(SCREEN_SCISSOR, true)?;
    add(WINDOW_SCISSOR, false)?;
    add(GENERIC_SCISSOR, false)?;
    if scan & VIEWPORT_SCISSOR_ON != 0 {
        add(VIEWPORT_SCISSOR, false)?;
    }
    let most = |values: Vec<i32>| values.into_iter().max().unwrap_or(0);
    let least = |values: Vec<i32>| values.into_iter().min().unwrap_or(0);
    Ok(Scissor {
        left: most(left_top.iter().map(|corner| corner.0).collect()),
        top: most(left_top.iter().map(|corner| corner.1).collect()),
        right: least(right_bottom.iter().map(|corner| corner.0).collect()),
        bottom: least(right_bottom.iter().map(|corner| corner.1).collect()),
    })
}
