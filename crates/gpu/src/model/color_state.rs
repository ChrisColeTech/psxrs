//! What the registers say about colour output, in words, for the draw survey. It only reads
//! registers, and nothing but the survey uses it. Target 0's fields are read out, and the
//! other bound targets' raw words follow.
//! reference-matched: shadPS4Plus `video_core/amdgpu/regs_color.h:49-93` (blend and colour
//! control), `:126-207` (a target's words), `regs_shader.h:141-160` (the export formats, four
//! bits a target), `regs.cpp:72-73,87` (the masks and the export format register).

use super::Registers;
use super::draw_state::color_target;
use crate::constants::registers::*;

/// One line with the colour output state: the export format, masks, blending, colour control
/// and each bound target's words.
pub fn describe(registers: &Registers) -> String {
    let control = registers.get(COLOR_CONTROL);
    let blend = registers.get(BLEND_CONTROL_0);
    let targets: Vec<String> = (0..COLOR_TARGETS)
        .filter(|index| color_target(registers, *index).is_some())
        .map(|index| target(registers, index))
        .collect();
    format!(
        "colour export format {:#x}; shader mask {:#x}; target mask {:#x}; blend control 0 \
         {blend:#x} (enabled {}); colour control {control:#x} (mode {}, logic operation {:#x}); \
         {}",
        registers.get(COLOR_EXPORT_FORMAT),
        registers.get(COLOR_SHADER_MASK),
        registers.get(COLOR_TARGET_MASK),
        blend >> 30 & 1,
        control >> 4 & 7,
        control >> 16 & 0xff,
        targets.join("; ")
    )
}

/// The fields of target 0, which a draw may have, and the raw words of any other.
fn target(registers: &Registers, index: u32) -> String {
    let base = COLOR_0_BASE + index * COLOR_TARGET_STRIDE;
    let word = |offset: u32| registers.get(base + offset);
    let (view, info, attribute) = (word(3), word(4), word(5));
    let raw = format!("target {index} view {view:#x} info {info:#x} attribute {attribute:#x}");
    if index != 0 {
        return raw;
    }
    let on = |bits: u32| info & bits != 0;
    format!(
        "{raw}: slices {} to {}, endian swap {}, fast clear {}, compression {}, blend clamp \
         {}, blend bypass {}, simple float {}, DCC {}, alternate tile mode {}, samples 2^{}, \
         fragments 2^{}, CMASK at {:#x}, FMASK at {:#x}, clear words {:#x} {:#x}",
        view & 0x7ff,
        view >> 13 & 0x7ff,
        info & COLOR_INFO_ENDIAN,
        on(COLOR_INFO_FAST_CLEAR),
        on(COLOR_INFO_COMPRESSION),
        on(COLOR_INFO_BLEND_CLAMP),
        on(COLOR_INFO_BLEND_BYPASS),
        on(1 << 17),
        on(COLOR_INFO_DCC),
        on(COLOR_INFO_ALTERNATE),
        attribute >> 12 & 7,
        attribute >> 15 & 3,
        u64::from(word(7)) << 8,
        u64::from(word(9)) << 8,
        word(11),
        word(12)
    )
}
