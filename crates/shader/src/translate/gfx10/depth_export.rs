//! gfx10's depth (`exp mrtz`) and null (`exp null`) exports. Which of an `mrtz` export's
//! channels the hardware takes is the program's `SPI_SHADER_Z_FORMAT` and `DB_SHADER_CONTROL`:
//! the depth, channel x, when `Z_EXPORT_ENABLE` is set and the format isn't `ZERO`; the stencil
//! (y), the sample mask (z) and alpha (w) when their own bits and the format say so.
//! reference-matched: rps5e `ps5gpu/src/pipeline/provider.rs:6465-6467` (depth: bit 0 and a
//! format; stencil: bit 1 and formats `32_GR`, `32_ABGR`), shadPS4Plus
//! `shader_recompiler/frontend/translate/export.cpp:148-165` (the enabled channels masked by
//! those bits and the format: depth, stencil, sample mask) and `video_core/amdgpu/
//! regs_depth.h` (`DB_SHADER_CONTROL`'s fields). A `null` export takes no channel.
//!
//! Rules here: the depth in a 32-bit format (`32_R`, `32_GR`, `32_AR`, `32_ABGR`). A stencil,
//! sample-mask or alpha channel the hardware would take, and a 16-bit format, are refused by
//! name; the flags (`done`, the valid mask) keep their meaning in every case.

use crate::constants::gfx10::{EXPORT_DEPTH, EXPORT_NULL};
use crate::constants::{FIELD_EXPORT, FIELD_REGISTER};
use crate::model::{Error, ExportControl, Instruction};
use crate::translate::Translator;

/// `SPI_SHADER_Z_FORMAT`: `ZERO`, and the formats with 32-bit channels.
const ZERO: u32 = 0;
const R32: u32 = 1;
const GR32: u32 = 2;
const AR32: u32 = 3;
const ABGR32: u32 = 9;
/// `DB_SHADER_CONTROL`: `Z_EXPORT_ENABLE`, the two stencil exports, `MASK_EXPORT_ENABLE`.
const Z_EXPORT: u32 = 1;
const STENCIL_EXPORTS: u32 = 0b110;
const MASK_EXPORT: u32 = 1 << 8;
/// The channels' bits in an export's enable mask.
const DEPTH: u8 = 0b0001;
const STENCIL: u8 = 0b0010;
const MASK: u8 = 0b0100;
const ALPHA: u8 = 0b1000;

/// What a gfx10 export carries to its target.
pub(in crate::translate) enum Carried {
    /// Nothing: only the flags count.
    Flags,
    /// The channels of this enable mask.
    Channels(u8),
}

impl Translator<'_> {
    /// For `mrtz` and `null`, which channels the hardware takes; `None` for any other target.
    pub(in crate::translate) fn special_export(
        &self,
        instruction: &Instruction,
        control: ExportControl,
    ) -> Result<Option<Carried>, Error> {
        match control.target {
            EXPORT_NULL => return Ok(Some(Carried::Flags)),
            EXPORT_DEPTH => {}
            _ => return Ok(None),
        }
        let Some((format, depth_control)) = self.binary.registers.depth_export else {
            let reason = "a depth export without the program's Z format and depth control";
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        };
        let enable = control.enable;
        let carries =
            |bit: u32, formats: &[u32]| depth_control & bit != 0 && formats.contains(&format);
        let other = [
            (
                STENCIL,
                carries(STENCIL_EXPORTS, &[GR32, ABGR32]),
                "a stencil",
            ),
            (MASK, carries(MASK_EXPORT, &[ABGR32]), "a sample mask"),
            (ALPHA, [AR32, ABGR32].contains(&format), "an alpha"),
        ];
        if let Some((_, _, what)) = other.iter().find(|it| enable & it.0 != 0 && it.1) {
            let reason = format!("{what} export from a pixel program has no rule");
            return Err(self.error(instruction, FIELD_EXPORT, reason));
        }
        // An export with no depth channel (`exp mrtz, off, off, off, off done vm`) only
        // carries its flags.
        if format == ZERO || depth_control & Z_EXPORT == 0 || enable & DEPTH == 0 {
            return Ok(Some(Carried::Flags));
        }
        if ![R32, GR32, AR32, ABGR32].contains(&format) {
            let reason = format!("a depth export in Z format {format} has no rule");
            return Err(self.error(instruction, FIELD_EXPORT, reason));
        }
        Ok(Some(Carried::Channels(DEPTH)))
    }
}
