//! What a draw into a target of two 32-bit floats may ask for. A draw that writes neither
//! channel can't change the target, so nothing here refuses it. Each refusal says what it
//! protects.

use shader::{ColorFormat, ExportControl};

use super::refuse;
use crate::constants::registers::*;
use crate::model::{Error, Registers, pipeline_state};

/// Red and green.
const CHANNELS: u32 = 0b11;

/// The channels that the draw's mask lets through.
pub(super) fn written(registers: &Registers) -> u32 {
    registers.get(COLOR_TARGET_MASK) & CHANNELS
}

/// Refuses what the registers ask of target 0, at `at`, when it would change what the draw
/// writes or what its texels then mean.
pub(super) fn state(registers: &Registers, at: u64) -> Result<(), Error> {
    let written = written(registers);
    if written == 0 {
        return Ok(());
    }
    let word = |offset: u32| registers.get(COLOR_0_BASE + offset);
    let (view, info, attribute) = (word(3), word(4), word(5));
    let asked = [
        // Another slice's texels are elsewhere, but its address is this target's.
        (view & 0x7ff, "a first slice"),
        // The channels' bytes would be swapped.
        (info & COLOR_INFO_ENDIAN, "an endian swap"),
        // CMASK may say that texels nothing drew hold the clear words.
        (info & COLOR_INFO_FAST_CLEAR, "fast clear"),
        // FMASK or DCC would say how to read the texels.
        (info & COLOR_INFO_COMPRESSION, "compression"),
        (info & COLOR_INFO_DCC, "DCC"),
        // The values may be clamped.
        (info & COLOR_INFO_BLEND_CLAMP, "a blend clamp"),
        // A pixel may be covered in part.
        (attribute & COLOR_ATTRIBUTE_SAMPLES, "more than one sample"),
    ];
    if let Some((bits, what)) = asked.iter().find(|(bits, _)| *bits != 0) {
        return refuse(&format!("{what} ({bits:#x})"), at);
    }
    // Any other operation would write something else than the program's values.
    let operation = registers.get(COLOR_CONTROL) >> 16 & 0xff;
    if operation != LOGIC_COPY {
        return refuse(&format!("logic operation {operation:#x}"), at);
    }
    // How the console blends 32-bit floats isn't settled. With the bypass it doesn't blend:
    // shadPS4Plus `renderer_vulkan/vk_pipeline_cache.cpp:387` and PS4Recomp
    // `pkg/runtime/modules/libSceGnmDriver/ps4_gnm_resources.mm:2330`.
    let blended = pipeline_state::blend(registers, 0).enabled;
    if blended && info & COLOR_INFO_BLEND_BYPASS == 0 {
        let control = registers.get(BLEND_CONTROL_0);
        return refuse(&format!("blending ({control:#x})"), at);
    }
    // A written channel that the program doesn't export would be something else's.
    let mask = registers.get(COLOR_SHADER_MASK) & 0xf;
    if written & !mask != 0 {
        let what = format!("channels {written:#x} written and shader mask {mask:#x}");
        return refuse(&what, at);
    }
    Ok(())
}

/// Refuses a program that doesn't export every channel the draw writes, which would leave it
/// undefined, or that exports one in another form than the export format says: the module
/// takes its form from the program.
pub(super) fn exports(
    registers: &Registers,
    exports: &[ExportControl],
    at: u64,
) -> Result<(), Error> {
    let written = written(registers);
    if written == 0 {
        return Ok(());
    }
    let register = registers.get(COLOR_EXPORT_FORMAT);
    let compressed = match ColorFormat::of(register, 0) {
        Some(ColorFormat::RedGreen32) => false,
        Some(ColorFormat::Float16) => true,
        _ => return refuse(&format!("export format {register:#x}"), at),
    };
    // An export with no channel enabled only carries its flags.
    let colors = exports.iter().filter(|it| it.target == 0 && it.enable != 0);
    if colors.clone().next().is_none() {
        return refuse("a program that exports no colour", at);
    }
    for export in colors {
        let enable = u32::from(export.enable);
        // Either bit of a compressed pair turns on both of its halves.
        let given = match compressed && enable & CHANNELS != 0 {
            true => CHANNELS,
            false => enable & CHANNELS,
        };
        if export.compressed != compressed || written & !given != 0 {
            let what = format!(
                "export format {register:#x}, channels {written:#x} written and an export of \
                 channels {enable:#x} (compressed: {})",
                export.compressed
            );
            return refuse(&what, at);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/float_pairs_drawn.rs"]
mod tests;
