//! A `_o` sample's constant texel offset (docs/waves/M7.md §17). The offset is a packed
//! address register before the coordinates (Sea Islands ISA MIMG addressing; shadPS4
//! `frontend/translate/vector_memory.cpp`, `PatchImageSampleArgs` reads it at `addr_reg++`
//! before every other address), and SPIR-V carries it only as `ConstOffset`, so the register
//! must hold a constant the wave model can read.

use rspirv::spirv::Word;

use super::Emitter;
use crate::constants::{TEXEL_OFFSET_BITS, TEXEL_OFFSET_STRIDE};
use crate::model::{Error, ImageShape, Operand};
use crate::wave::facts::Facts;

impl Emitter<'_> {
    /// The constant a VGPR holds at this instruction, when the program plainly set it with a
    /// `v_mov_b32` of a literal since the last branch. A register the program never wrote is
    /// 0, as the wave model's registers start. A register set anywhere else is not read as a
    /// constant.
    fn constant_vgpr(&self, register: u8) -> Option<u32> {
        for at in (0..self.at).rev() {
            let instruction = self.instructions[at];
            if Facts::branches(&instruction) {
                return None;
            }
            if instruction.destination != Operand::Vgpr(register) {
                continue;
            }
            if self.facts.names[at] == "v_mov_b32"
                && let Operand::Constant(value) = instruction.sources[0]
            {
                return Some(value);
            }
            return None;
        }
        Some(0)
    }

    /// The packed offset as SPIR-V's `ConstOffset`: six-bit signed counts, one per coordinate
    /// that has a derivative (a layer has none), as the draw path's
    /// `translate/image_address.rs::texel_offset`.
    pub(super) fn image_texel_offset(
        &mut self,
        register: u8,
        shape: ImageShape,
    ) -> Result<Word, Error> {
        let Some(packed) = self.constant_vgpr(register) else {
            return Err(
                self.refusal("the texel offset isn't a constant a v_mov_b32 wrote in this block")
            );
        };
        let spare = i8::BITS - TEXEL_OFFSET_BITS;
        let mut counts = Vec::new();
        for axis in 0..shape.derivatives() {
            let field = (packed >> (axis as u32 * TEXEL_OFFSET_STRIDE)) as u8;
            let signed = ((field << spare) as i8) >> spare;
            counts.push(self.b.constant_bit32(self.ty.i32, signed as u32));
        }
        if let [one] = counts.as_slice() {
            return Ok(*one);
        }
        let vector = self.b.type_vector(self.ty.i32, counts.len() as u32);
        Ok(self.b.constant_composite(vector, counts))
    }
}
