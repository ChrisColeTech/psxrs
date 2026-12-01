//! A draw's fixed-function state: viewport 0, the scissor, rasterization, blending and the
//! primitive type.
//!
//! reference-matched: rps5e `ps5gpu/src/render/mod.rs:233-250,550-563,1369-1390,1466-1515,
//! 1623-1643` and AnyPS5 `Graphics/src/State.cpp:1778-1806,1905-1930,2033-2068`.
//!
//! **Primitive type 7 is a rectangle list in both** (AnyPS5 gives 17, the PS4's number, the
//! same meaning), and 4 is a triangle list. Neither reference compares the type with
//! `VGT_GS_OUT_PRIM_TYPE`. Here the value the title sets with each type is required (3 with 7,
//! and 2 with 4), so any other pair stops by name. AnyPS5 turns culling off for rectangles and
//! rps5e doesn't, so a rectangle list that culls is refused.

use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::model::pipeline_state::{Blend, Raster, Scissor, Viewport, blend_equation};

const TRIANGLES: u32 = 4;
const RECTANGLES: u32 = 7;
/// Every scale and offset is on, and the program's position is divided by its w.
const TRANSFORM: u32 = 0x43f;
/// Clip-space depth from 0 to w.
const DEPTH_FROM_ZERO: u32 = 1 << 19;
/// Cull front, cull back and front face, then the two polygon types, which are only used in
/// polygon mode (bits 3 and 4).
const RASTER_BITS: u32 = 0x7e7;
const CULLING: u32 = 3;
const VIEWPORT_SCISSOR_ON: u32 = 2;
/// The rule that draws in every combination of clip rectangles. Their corners aren't read.
const EVERYWHERE: u32 = 0xffff;
const FILLED: u32 = 2;

/// Whether the draw's triangles are rectangles.
pub(super) fn rectangles(reader: Reader<'_>, count: u32) -> Result<bool, Error> {
    let primitive = reader.0.user_config(PRIMITIVE);
    let (output, rectangles) = match primitive {
        TRIANGLES => (2, false),
        RECTANGLES => (3, true),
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
    Ok(rectangles)
}

pub(super) fn raster(reader: Reader<'_>, rectangles: bool) -> Result<Raster, Error> {
    let clip = reader.only(CLIP_CONTROL, DEPTH_FROM_ZERO, "clipping")?;
    let raster = reader.only(RASTER_CONTROL, RASTER_BITS, "rasterization")?;
    if rectangles && raster & CULLING != 0 {
        return refuse(format!(
            "a rectangle list that culls: context register {RASTER_CONTROL:#x} is {raster:#x}"
        ));
    }
    Ok(Raster {
        cull_front: raster & 1 != 0,
        cull_back: raster & 2 != 0,
        front_clockwise: raster & 4 != 0,
        polygon_mode: FILLED,
        clip_disabled: false,
        depth_minus_one_to_one: clip & DEPTH_FROM_ZERO == 0,
    })
}

/// The viewport. `clear` is the depth every pixel gets, in a draw that clears. `tested` says
/// the draw's own depth is used; otherwise its range is only held to what the device takes.
pub(super) fn viewport(
    reader: Reader<'_>,
    raster: &Raster,
    clear: Option<f32>,
    tested: bool,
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
    let depths = [near, far];
    if tested && clear.is_none() && depths.iter().any(|v| !(0.0..=1.0).contains(v)) {
        return refuse(format!("a depth test with depths from {near} to {far}"));
    }
    let [min_depth, max_depth] = match clear {
        Some(depth) => [depth, depth],
        None => depths.map(|depth| depth.clamp(0.0, 1.0)),
    };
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

/// Target 0's blending. The factors of an equation that is off aren't read.
pub(super) fn blend(reader: Reader<'_>, write_mask: u32) -> Result<Blend, Error> {
    let mut blend = blend_equation(reader.get(BLEND_CONTROL)?, write_mask);
    if !blend.enabled {
        (blend.color, blend.alpha) = ((1, 0, 0), (1, 0, 0));
    }
    Ok(blend)
}
