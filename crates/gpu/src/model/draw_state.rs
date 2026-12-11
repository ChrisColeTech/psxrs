//! What the registers say about a draw, read out as plain values: the bound programs and the
//! render targets. Pure decoding; nothing here touches memory or a device.
//! reference-matched: shadPS4Plus `video_core/amdgpu/regs_shader.h:56-85` (a program's address
//! is 40 bits in units of 256 bytes; the user-data count is bits 1-5 of the second resource
//! word), `regs_color.h:108-200` (a target's base in units of 256 bytes, pitch and slice in
//! tiles of 8 and 64 texels, the info word's format in bits 2-6, number type in bits 8-10 and
//! component swap in bits 11-12, the attribute word's tile mode in bits 0-4).

use super::{Draw, Registers};
use crate::constants::registers::*;

/// A shader stage's bound program.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StageProgram {
    /// Guest address of the first instruction; 0 when no program is bound.
    pub address: u64,
    /// The user-data words the stage starts with, as many as the program declares.
    pub user_data: Vec<u32>,
}

/// One bound color target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorTarget {
    pub address: u64,
    /// Texels per row in memory, and rows.
    pub pitch: u32,
    pub height: u32,
    pub format: u32,
    pub number_type: u32,
    pub component_swap: u32,
    /// The tile mode index; `None` for the general linear layout.
    pub tile_mode: Option<u32>,
}

pub fn stage_program(registers: &Registers, base: u32) -> StageProgram {
    let low = u64::from(registers.get(base));
    let high = u64::from(registers.get(base + 1) & 0xff);
    let count = (registers.get(base + 3) >> 1 & 0x1f) as usize;
    StageProgram {
        address: (low | high << 32) << 8,
        user_data: registers.run(base + 4, count),
    }
}

/// Color target `index` (0 to 7), when one is bound.
pub fn color_target(registers: &Registers, index: u32) -> Option<ColorTarget> {
    let base = COLOR_0_BASE + index * COLOR_TARGET_STRIDE;
    let [address, pitch, slice, view, info, attribute] = registers.run(base, 6)[..] else {
        return None;
    };
    let format = info >> 2 & 0x1f;
    if address == 0 || format == 0 {
        return None;
    }
    let linear_general = info & 1 << 7 != 0;
    let pitch = ((pitch & 0x7ff) + 1) * 8;
    let start = if linear_general { view & 0xff } else { 0 };
    Some(ColorTarget {
        address: u64::from(address) << 8 | u64::from(start),
        pitch,
        height: ((slice & 0x3f_ffff) + 1) * 64 / pitch,
        format,
        number_type: info >> 8 & 7,
        component_swap: info >> 11 & 3,
        tile_mode: (!linear_general).then_some(attribute & 0x1f),
    })
}

/// One line naming what a draw uses, for a stop that has to say what it could not do.
pub fn describe(registers: &Registers, draw: &Draw) -> String {
    let vertex = stage_program(registers, VERTEX_PROGRAM);
    let pixel = stage_program(registers, PIXEL_PROGRAM);
    let targets: Vec<String> = (0..COLOR_TARGETS)
        .filter_map(|index| {
            let target = color_target(registers, index)?;
            Some(format!(
                "target {index} at {:#x} {}x{} format {} type {} tile mode {:?}",
                target.address,
                target.pitch,
                target.height,
                target.format,
                target.number_type,
                target.tile_mode
            ))
        })
        .collect();
    format!(
        "{draw:?}; primitive type {}; stages {:#x}; vertex program at {:#x} ({} user words); \
         pixel program at {:#x} ({} user words); pixel inputs {:#x}; depth info {:#x}; {}",
        registers.get(PRIMITIVE_TYPE),
        registers.get(SHADER_STAGES),
        vertex.address,
        vertex.user_data.len(),
        pixel.address,
        pixel.user_data.len(),
        registers.get(PIXEL_INPUT_ENABLE),
        registers.get(DEPTH_INFO),
        if targets.is_empty() {
            "no color target".to_owned()
        } else {
            targets.join("; ")
        }
    )
}
