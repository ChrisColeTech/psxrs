//! `v_cvt_pk*_16`: two values as the 16-bit halves of one word.

use super::{COMPARE_EQUAL, COMPARE_GREATER};
use crate::constants::COMPARE_LESS;
use crate::constants::gfx10_opcodes::vop3;
use crate::model::{BinaryOp as Op, Domain, Error, Instruction, UnaryOp, ValueId};
use crate::translate::Translator;

const HALF_MASK: u32 = 0xffff;
const BYTE_MASK: u32 = 0xff;
const BYTE_INDEX_MASK: u32 = 3;
const BYTE_TO_BIT_SHIFT: u32 = 3;
const SNORM_LIMIT: i32 = 0x7fff;

impl Translator<'_> {
    /// `v_cvt_pk_u8_f32 d, x, n, w`: `x` rounded to the nearest integer, ties to even, held to
    /// 0..=255 (NaN 0), as byte `n & 3` of `w` (RDNA ISA; reference-matched: rps5e
    /// `translate/float.rs` `VCvtPkU8F32`, whose hardware rows round 1.5 to 2).
    pub(super) fn byte_pack(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let value = self.source(instruction, 0, true)?;
        let place = self.source(instruction, 1, false)?;
        let into = self.source(instruction, 2, false)?;
        let nearest = self.unary(UnaryOp::RoundEven, value)?;
        let integer = self.unary(UnaryOp::FloatToUnsigned, nearest)?;
        let byte = self.with(Op::UnsignedMinimum, integer, BYTE_MASK)?;
        let index = self.with(Op::And, place, BYTE_INDEX_MASK)?;
        let shift = self.with(Op::ShiftLeft, index, BYTE_TO_BIT_SHIFT)?;
        let mask = self.constant(BYTE_MASK)?;
        let hole = self.binary(Op::ShiftLeft, mask, shift)?;
        let keep = self.unary(UnaryOp::Not, hole)?;
        let kept = self.binary(Op::And, into, keep)?;
        let moved = self.binary(Op::ShiftLeft, byte, shift)?;
        let result = self.binary(Op::Or, kept, moved)?;
        self.write(instruction, instruction.destination, result)
    }

    /// One source as the 16 bits it becomes: an integer held to their range, or a float from
    /// 0 (or -1) to 1 scaled to it and rounded to nearest even.
    pub(super) fn packed_half(
        &mut self,
        instruction: &Instruction,
        number: u16,
        value: ValueId,
    ) -> Result<ValueId, Error> {
        let mask = self.constant(HALF_MASK)?;
        let (least, most) = match number {
            vop3::V_CVT_PK_U16_U32 => {
                return self.binary(Op::UnsignedMinimum, value, mask);
            }
            vop3::V_CVT_PKNORM_U16_F32 => {
                let integer = self.normalized_integer(value, 0.0, HALF_MASK as f32)?;
                return self.binary(Op::And, integer, mask);
            }
            vop3::V_CVT_PKNORM_I16_F32 => {
                let limit = SNORM_LIMIT as f32;
                let integer = self.normalized_integer(value, -1.0, limit)?;
                return self.binary(Op::And, integer, mask);
            }
            vop3::V_CVT_PK_I16_I32 => (i32::from(i16::MIN), SNORM_LIMIT),
            _ => return Err(self.untranslated(instruction)),
        };
        let (least, most) = (
            self.constant(least.cast_unsigned())?,
            self.constant(most.cast_unsigned())?,
        );
        let raised = self.binary(Op::SignedMaximum, value, least)?;
        let held = self.binary(Op::SignedMinimum, raised, most)?;
        self.binary(Op::And, held, mask)
    }

    /// `value`, held to `low` up to 1, times `most`: the exact product, rounded once to the
    /// nearest integer, ties to even. NaN gives 0.
    ///
    /// The product is rounded to a float first. That can only change the answer by landing
    /// on a half that the exact product is just beside, so there the sign of what was lost
    /// decides. `most + 1` is a power of two, which makes the first step exact, and what was
    /// lost when the value is taken off again is what two more subtractions leave.
    fn normalized_integer(
        &mut self,
        value: ValueId,
        low: f32,
        most: f32,
    ) -> Result<ValueId, Error> {
        let (low, one) = (
            self.constant(low.to_bits())?,
            self.constant(1.0_f32.to_bits())?,
        );
        let raised = self.binary(Op::FloatMaximum, value, low)?;
        let held = self.binary(Op::FloatMinimum, raised, one)?;
        let power = self.constant((most + 1.0).to_bits())?;
        let exact = self.binary(Op::FloatMultiply, held, power)?;
        let product = self.binary(Op::FloatSubtract, exact, held)?;
        let removed = self.binary(Op::FloatSubtract, exact, product)?;
        let lost = self.binary(Op::FloatSubtract, removed, held)?;
        let floor = self.unary(UnaryOp::Floor, product)?;
        let next = self.binary(Op::FloatAdd, floor, one)?;
        let fraction = self.binary(Op::FloatSubtract, product, floor)?;
        let (zero, half) = (self.constant(0)?, self.constant(0.5_f32.to_bits())?);
        let is_half = self.compare_values(Domain::Float, COMPARE_EQUAL, fraction, half)?;
        let more = self.compare_values(Domain::Float, COMPARE_GREATER, lost, zero)?;
        let less = self.compare_values(Domain::Float, COMPARE_LESS, lost, zero)?;
        let (up, down) = (self.and(is_half, more)?, self.and(is_half, less)?);
        let nearest = self.unary(UnaryOp::RoundEven, product)?;
        let rounded = self.select(down, floor, nearest)?;
        let rounded = self.select(up, next, rounded)?;
        let integer = self.unary(UnaryOp::FloatToSigned, rounded)?;
        let nan = self.is_nan(value)?;
        self.select(nan, zero, integer)
    }
}
