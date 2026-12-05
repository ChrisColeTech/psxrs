//! VOP3P: packed 16-bit math, each half on its own, and the mixed-precision multiply-adds
//! (ISA text, "VOP3P"). A 16-bit float is widened to 32 bits, which is exact; the result is
//! rounded once (`half_round.rs`). A mixed result written to one half keeps the other half
//! of its register (`halves.rs`).

use super::halves::{HALF_BITS, HALF_MASK};
use crate::constants::SIGN_BIT;
use crate::constants::gfx10::FIELD_PACKED;
use crate::constants::gfx10_opcodes::vop3p;
use crate::model::{
    BinaryOp as Op, Control, Error, Instruction, Packed, TernaryOp, UnaryOp, ValueId, ValueKind,
};
use crate::translate::Translator;

const HALF_SIGN: u32 = 0x8000;
const SHIFT_MASK_16: u32 = 15;

/// Which result half is being computed.
#[derive(Clone, Copy, PartialEq)]
enum Lane {
    Low,
    High,
}

impl Translator<'_> {
    pub(super) fn packed(&mut self, instruction: &Instruction, number: u16) -> Result<(), Error> {
        let Control::Packed(packed) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        let result = match number {
            vop3p::V_FMA_MIX_F32 => {
                let sum = self.mixed_sum(instruction, packed)?;
                self.clamped(packed, sum)?
            }
            vop3p::V_FMA_MIXLO_F16 | vop3p::V_FMA_MIXHI_F16 => {
                let (sum, lost) = self.mixed_sum_with_loss(instruction, packed)?;
                let sum = self.clamped(packed, sum)?;
                let half = self.half_nearest(sum, Some(lost))?;
                self.in_half(instruction, half, number == vop3p::V_FMA_MIXHI_F16)?
            }
            _ => {
                let low = self.packed_lane(instruction, packed, number, Lane::Low)?;
                let high = self.packed_lane(instruction, packed, number, Lane::High)?;
                let high = self.with(Op::ShiftLeft, high, HALF_BITS)?;
                self.binary(Op::Or, low, high)?
            }
        };
        self.write(instruction, instruction.destination, result)
    }

    fn clamped(&mut self, packed: Packed, value: ValueId) -> Result<ValueId, Error> {
        match packed.clamp {
            true => self.unary(UnaryOp::Saturate, value),
            false => Ok(value),
        }
    }

    /// A mixed source: a 16-bit float (its half picked by `op_sel`) widened, or a 32-bit
    /// float; then `neg_hi` takes its absolute value and `neg_lo` negates it.
    fn mixed_source(
        &mut self,
        instruction: &Instruction,
        packed: Packed,
        index: usize,
    ) -> Result<ValueId, Error> {
        let mut value = match Packed::bit(packed.op_sel_hi, index) {
            true => {
                let half = Packed::bit(packed.op_sel, index);
                let bits = self.source_half(instruction, index, half)?;
                self.unary(UnaryOp::HalfToFloat, bits)?
            }
            false => self.read(instruction, instruction.sources[index])?,
        };
        if Packed::bit(packed.neg_hi, index) {
            value = self.with(Op::And, value, !SIGN_BIT)?;
        }
        if Packed::bit(packed.neg_lo, index) {
            value = self.with(Op::Xor, value, SIGN_BIT)?;
        }
        Ok(value)
    }

    fn mixed_sources(
        &mut self,
        instruction: &Instruction,
        packed: Packed,
    ) -> Result<[ValueId; 3], Error> {
        let a = self.mixed_source(instruction, packed, 0)?;
        let b = self.mixed_source(instruction, packed, 1)?;
        let c = self.mixed_source(instruction, packed, 2)?;
        Ok([a, b, c])
    }

    fn mixed_sum(&mut self, instruction: &Instruction, packed: Packed) -> Result<ValueId, Error> {
        let operands = self.mixed_sources(instruction, packed)?;
        let op = TernaryOp::FusedMultiplyAdd;
        self.word(ValueKind::Ternary { op, operands })
    }

    fn mixed_sum_with_loss(
        &mut self,
        instruction: &Instruction,
        packed: Packed,
    ) -> Result<(ValueId, ValueId), Error> {
        let operands = self.mixed_sources(instruction, packed)?;
        self.fused_with_loss(operands)
    }

    /// One half of a packed result, in the low 16 bits.
    fn packed_lane(
        &mut self,
        instruction: &Instruction,
        packed: Packed,
        number: u16,
        lane: Lane,
    ) -> Result<ValueId, Error> {
        let (select, negate) = match lane {
            Lane::Low => (packed.op_sel, packed.neg_lo),
            Lane::High => (packed.op_sel_hi, packed.neg_hi),
        };
        let integer = matches!(
            number,
            vop3p::V_PK_ADD_I16 | vop3p::V_PK_SUB_I16 | vop3p::V_PK_LSHLREV_B16
        );
        let count = if number == vop3p::V_PK_FMA_F16 { 3 } else { 2 };
        if integer && (packed.clamp || (packed.neg_lo | packed.neg_hi) != 0) {
            let reason = "a clamp or negation of 16-bit integers has no rule";
            return Err(self.error(instruction, FIELD_PACKED, reason));
        }
        let mut halves = Vec::with_capacity(count);
        for index in 0..count {
            let mut bits = self.source_half(instruction, index, Packed::bit(select, index))?;
            if Packed::bit(negate, index) {
                bits = self.with(Op::Xor, bits, HALF_SIGN)?;
            }
            halves.push(match integer {
                true => bits,
                false => self.unary(UnaryOp::HalfToFloat, bits)?,
            });
        }
        let (a, b) = (halves[0], halves[1]);
        let integer_result = match number {
            vop3p::V_PK_ADD_I16 => Some(self.binary(Op::Add, a, b)?),
            vop3p::V_PK_SUB_I16 => Some(self.binary(Op::Subtract, a, b)?),
            vop3p::V_PK_LSHLREV_B16 => {
                let shift = self.with(Op::And, a, SHIFT_MASK_16)?;
                Some(self.binary(Op::ShiftLeft, b, shift)?)
            }
            _ => None,
        };
        if let Some(result) = integer_result {
            return self.with(Op::And, result, HALF_MASK);
        }
        let (value, lost) = match number {
            vop3p::V_PK_ADD_F16 => (self.binary(Op::FloatAdd, a, b)?, None),
            vop3p::V_PK_MUL_F16 => (self.binary(Op::FloatMultiply, a, b)?, None),
            vop3p::V_PK_MIN_F16 => (self.binary(Op::FloatMinimum, a, b)?, None),
            vop3p::V_PK_MAX_F16 => (self.binary(Op::FloatMaximum, a, b)?, None),
            vop3p::V_PK_FMA_F16 => {
                let (sum, lost) = self.fused_with_loss([a, b, halves[2]])?;
                (sum, Some(lost))
            }
            _ => return Err(self.untranslated(instruction)),
        };
        let value = self.clamped(packed, value)?;
        self.half_nearest(value, lost)
    }
}
