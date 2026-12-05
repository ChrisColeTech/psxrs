//! `v_interp_p1ll_f16` and `v_interp_p2_f16` (docs/waves/RDNA.md, "W-BUFFERS batch 9
//! design"; rps5e `translate/float.rs` `interp_f16`, `ps5gpu/src/shader/io.rs`
//! `interp_param_half`). A channel holds two 16-bit floats; the module reads the word each
//! vertex wrote (`Input::VertexWord`). The parameters are the first vertex's half (`P0`) and
//! the other two's minus it, rounded once to 16 bits (`P10`, `P20`), all exact as 32-bit
//! floats. `p1ll` is `P10 * I + P0` rounded once to 32 bits; `p2` is `P20 * J + p1` rounded
//! once to 16 bits (`half_round.rs`'s fused rule) and written to one half of the
//! destination, the other half kept (`halves.rs`).

use super::halves::{HALF_BITS, HALF_MASK};
use crate::constants::FIELD_INTERPOLATION;
use crate::model::{
    BinaryOp as Op, Error, HalfInterpolation, Input, Instruction, ShaderStage, TernaryOp, UnaryOp,
    ValueId, ValueKind,
};
use crate::translate::Translator;

impl Translator<'_> {
    /// The 16-bit float vertex `vertex` wrote to the half, as a 32-bit float.
    fn vertex_half(&mut self, control: HalfInterpolation, vertex: u8) -> Result<ValueId, Error> {
        let mut word = self.word(ValueKind::Input(Input::VertexWord {
            index: control.attribute,
            channel: control.channel,
            vertex,
        }))?;
        if control.high {
            word = self.with(Op::ShiftRightLogical, word, HALF_BITS)?;
        }
        let half = self.with(Op::And, word, HALF_MASK)?;
        self.unary(UnaryOp::HalfToFloat, half)
    }

    /// `P10` (vertex 1) or `P20` (vertex 2): the vertex's half minus the first's, rounded to
    /// 16 bits, as a 32-bit float.
    fn half_difference(
        &mut self,
        control: HalfInterpolation,
        vertex: u8,
    ) -> Result<ValueId, Error> {
        let (other, first) = (
            self.vertex_half(control, vertex)?,
            self.vertex_half(control, 0)?,
        );
        let difference = self.binary(Op::FloatSubtract, other, first)?;
        let half = self.half_nearest(difference, None)?;
        self.unary(UnaryOp::HalfToFloat, half)
    }

    /// `second`: `v_interp_p2_f16`; otherwise `v_interp_p1ll_f16`.
    pub(super) fn half_interpolation(
        &mut self,
        instruction: &Instruction,
        control: HalfInterpolation,
        second: bool,
    ) -> Result<(), Error> {
        if self.binary.stage != ShaderStage::Pixel {
            let reason = "an interpolation outside a pixel program";
            return Err(self.error(instruction, FIELD_INTERPOLATION, reason));
        }
        let weight = self.read(instruction, instruction.sources[0])?;
        let value = if second {
            let difference = self.half_difference(control, 2)?;
            let partial = self.read(instruction, instruction.sources[1])?;
            let (sum, lost) = self.fused_with_loss([difference, weight, partial])?;
            let half = self.half_nearest(sum, Some(lost))?;
            self.in_half(instruction, half, control.high_result)?
        } else {
            let difference = self.half_difference(control, 1)?;
            let first = self.vertex_half(control, 0)?;
            let op = TernaryOp::FusedMultiplyAdd;
            let operands = [difference, weight, first];
            self.word(ValueKind::Ternary { op, operands })?
        };
        self.write(instruction, instruction.destination, value)
    }
}
