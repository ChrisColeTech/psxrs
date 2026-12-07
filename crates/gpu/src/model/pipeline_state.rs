//! The fixed-function state of a draw, read out of the registers as plain values.
//! reference-matched: shadPS4Plus `video_core/amdgpu/regs_primitive.h` (clipper, polygon,
//! scissor, viewport and mode control fields), `regs_color.h:10-75` (blend and color control),
//! `regs_depth.h:35-52` (depth control), `regs_vertex.h:10-28` (primitive types),
//! `renderer_vulkan/vk_rasterizer.cpp:997-1103` (the viewport rectangle is offset - scale to
//! offset + scale; the depth range by clip space; the scissor is the intersection of the
//! screen, window and generic scissors, and of the viewport's own when the mode enables it).

use super::Registers;
use crate::constants::registers::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    /// Negative when the title's y axis points up.
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

/// A scissor rectangle: left, top, right, bottom (right and bottom exclusive).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scissor {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Raster {
    pub cull_front: bool,
    pub cull_back: bool,
    pub front_clockwise: bool,
    /// 0 points, 1 lines, 2 filled.
    pub polygon_mode: u32,
    /// Clipping is off: primitives are not cut at the view volume.
    pub clip_disabled: bool,
    /// Clip-space depth runs from -w to w rather than 0 to w.
    pub depth_minus_one_to_one: bool,
    /// The least and greatest depth that depth is clamped to, as their bits. `None` is the
    /// viewport's own range, as in every PS4 draw.
    pub depth_clamp: Option<[u32; 2]>,
    /// The depth bias of both faces, as the bits of the constant factor, the clamp and the
    /// slope factor; `None` is no bias.
    pub depth_bias: Option<[u32; 3]>,
    /// A triangle covers every pixel it touches (conservative rasterization, overestimating).
    pub conservative: bool,
}

/// One target's blend equation, in the register's own factor and function numbers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Blend {
    pub enabled: bool,
    pub color: (u32, u32, u32),
    pub alpha: (u32, u32, u32),
    /// Bit 0 red, 1 green, 2 blue, 3 alpha.
    pub write_mask: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DepthTest {
    pub test: bool,
    pub write: bool,
    pub compare: u32,
    pub stencil: bool,
}

fn float(registers: &Registers, register: u32) -> f32 {
    f32::from_bits(registers.get(register))
}

/// Viewport 0, or `None` when its x scale is zero (no viewport was set).
pub fn viewport(registers: &Registers) -> Option<Viewport> {
    let control = registers.get(VIEWPORT_CONTROL);
    let part = |bit: u32, index: u32, otherwise: f32| match control & 1 << bit {
        0 => otherwise,
        _ => float(registers, VIEWPORT_0 + index),
    };
    if float(registers, VIEWPORT_0) == 0.0 {
        return None;
    }
    let (x_scale, x_offset) = (part(0, 0, 1.0), part(1, 1, 0.0));
    let (y_scale, y_offset) = (part(2, 2, 1.0), part(3, 3, 0.0));
    let (z_scale, z_offset) = (part(4, 4, 1.0), part(5, 5, 0.0));
    let near = match raster(registers).depth_minus_one_to_one {
        true => z_offset - z_scale,
        false => z_offset,
    };
    Some(Viewport {
        x: x_offset - x_scale,
        y: y_offset - y_scale,
        width: x_scale * 2.0,
        height: y_scale * 2.0,
        min_depth: near.clamp(0.0, 1.0),
        max_depth: (z_offset + z_scale).clamp(0.0, 1.0),
    })
}

/// The scissor every enabled scissor rectangle leaves.
pub fn scissor(registers: &Registers) -> Scissor {
    let signed = |register: u32| {
        let word = registers.get(register);
        (i32::from(word as i16), i32::from((word >> 16) as i16))
    };
    let unsigned = |register: u32| {
        let word = registers.get(register);
        ((word & 0x7fff) as i32, (word >> 16 & 0x7fff) as i32)
    };
    let offset = match registers.get(WINDOW_SCISSOR) >> 31 {
        0 => signed(WINDOW_OFFSET),
        _ => (0, 0),
    };
    let mut left_top = vec![signed(SCREEN_SCISSOR)];
    let mut right_bottom = vec![signed(SCREEN_SCISSOR + 1)];
    for register in [WINDOW_SCISSOR, GENERIC_SCISSOR] {
        let (left, top) = unsigned(register);
        let (right, bottom) = unsigned(register + 1);
        left_top.push((left + offset.0, top + offset.1));
        right_bottom.push((right + offset.0, bottom + offset.1));
    }
    if registers.get(MODE_CONTROL) & 2 != 0 {
        left_top.push(unsigned(VIEWPORT_SCISSOR_0));
        right_bottom.push(unsigned(VIEWPORT_SCISSOR_0 + 1));
    }
    let most = |values: &[(i32, i32)], pick: fn(&(i32, i32)) -> i32| {
        values.iter().map(pick).max().unwrap_or(0)
    };
    let least = |values: &[(i32, i32)], pick: fn(&(i32, i32)) -> i32| {
        values.iter().map(pick).min().unwrap_or(0)
    };
    Scissor {
        left: most(&left_top, |pair| pair.0).max(0),
        top: most(&left_top, |pair| pair.1).max(0),
        right: least(&right_bottom, |pair| pair.0).max(0),
        bottom: least(&right_bottom, |pair| pair.1).max(0),
    }
}

pub fn raster(registers: &Registers) -> Raster {
    let polygon = registers.get(POLYGON_CONTROL);
    let clipper = registers.get(CLIPPER_CONTROL);
    Raster {
        cull_front: polygon & 1 != 0,
        cull_back: polygon & 2 != 0,
        front_clockwise: polygon & 4 != 0,
        polygon_mode: match polygon >> 3 & 3 {
            0 => 2,
            _ => polygon >> 5 & 7,
        },
        clip_disabled: clipper & 1 << 16 != 0 || registers.get(PRIMITIVE_TYPE) == RECT_LIST,
        depth_minus_one_to_one: clipper & 1 << 19 == 0,
        depth_clamp: None,
        depth_bias: None,
        conservative: false,
    }
}

/// Target `index`'s blend equation and write mask.
pub fn blend(registers: &Registers, index: u32) -> Blend {
    let mask = registers.get(COLOR_TARGET_MASK) >> (index * 4) & 0xf;
    blend_equation(registers.get(BLEND_CONTROL_0 + index), mask)
}

/// A blend control word's equation, which has the same fields on both consoles (gfx10: rps5e
/// `ps5gpu/src/render/mod.rs:551-563`).
pub fn blend_equation(control: u32, write_mask: u32) -> Blend {
    let color = (control & 0x1f, control >> 5 & 7, control >> 8 & 0x1f);
    let separate = (
        control >> 16 & 0x1f,
        control >> 21 & 7,
        control >> 24 & 0x1f,
    );
    Blend {
        enabled: control & 1 << 30 != 0,
        color,
        alpha: if control & 1 << 29 != 0 {
            separate
        } else {
            color
        },
        write_mask,
    }
}

pub fn depth_test(registers: &Registers) -> DepthTest {
    let control = registers.get(DEPTH_CONTROL);
    DepthTest {
        stencil: control & 1 != 0,
        test: control & 2 != 0,
        write: control & 4 != 0,
        compare: control >> 4 & 7,
    }
}
