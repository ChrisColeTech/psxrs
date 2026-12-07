//! One component of a formatted element, as the register gets it.

use super::COMPARE_EQUAL;
use crate::constants::{COMPARE_LESS, HALF_BITS, SIGN_BIT};
use crate::model::gfx10::{BufferFormat, NumberFormat};
use crate::model::{BinaryOp as Op, Domain, Error, TernaryOp, UnaryOp, ValueId, ValueKind};
use crate::translate::Translator;

/// A 32-bit float's fraction bits, and what a small float's exponent is smaller by, in place.
const FRACTION_BITS: u32 = 23;
const REBIAS: u32 = (127 - 15) << FRACTION_BITS;
/// A small float's exponent: five bits. All ones are infinity or NaN.
const SMALL_EXPONENT_BITS: u32 = 5;
const SMALL_SPECIAL: u32 = 31;
/// Its smallest normal exponent. Below it, the fraction counts steps of 2 to the power of
/// this less the number of fraction bits.
const SMALL_LEAST: i32 = -14;

impl Translator<'_> {
    pub(super) fn component(
        &mut self,
        words: &[ValueId],
        format: BufferFormat,
        component: usize,
    ) -> Result<ValueId, Error> {
        let missing = || Error::InvalidIr(format!("{format:?} has no component {component}"));
        let (first, width) = format.component(component).ok_or_else(missing)?;
        let word = *words
            .get((first / u32::BITS) as usize)
            .ok_or_else(missing)?;
        let field = self.field(word, first % u32::BITS, width, format.number.is_signed())?;
        let largest = |bits: u32| u32::MAX >> (u32::BITS - bits);
        match format.number {
            NumberFormat::Uint | NumberFormat::Sint => Ok(field),
            NumberFormat::Uscaled => self.unary(UnaryOp::UnsignedToFloat, field),
            NumberFormat::Sscaled => self.unary(UnaryOp::SignedToFloat, field),
            NumberFormat::Unorm => {
                let float = self.unary(UnaryOp::UnsignedToFloat, field)?;
                self.quotient(float, largest(width))
            }
            NumberFormat::Snorm => {
                // The lowest integer is -1 too.
                let most = largest(width - 1);
                let held = self.with(Op::SignedMaximum, field, most.wrapping_neg())?;
                let float = self.unary(UnaryOp::SignedToFloat, held)?;
                self.quotient(float, most)
            }
            NumberFormat::Float if width == u32::BITS => Ok(field),
            NumberFormat::Float => self.small_float(field, width),
        }
    }

    /// `width` bits of a word from bit `first` on, extended by their sign when `signed`.
    pub(super) fn field(
        &mut self,
        word: ValueId,
        first: u32,
        width: u32,
        signed: bool,
    ) -> Result<ValueId, Error> {
        if width == u32::BITS {
            return Ok(word);
        }
        let raised = match u32::BITS - first - width {
            0 => word,
            above => self.with(Op::ShiftLeft, word, above)?,
        };
        let shift = if signed {
            Op::ShiftRightArithmetic
        } else {
            Op::ShiftRightLogical
        };
        self.with(shift, raised, u32::BITS - width)
    }

    /// `value / divisor` rounded once, for whole numbers no larger than the divisor. A
    /// division in SPIR-V may be 2.5 units off. Here the product's error is found exactly
    /// and taken off again. A test compares every value of every width with the exact
    /// quotient.
    pub(super) fn quotient(&mut self, value: ValueId, divisor: u32) -> Result<ValueId, Error> {
        let reciprocal = self.constant((1.0 / divisor as f32).to_bits())?;
        let negative = self.constant((-(divisor as f32)).to_bits())?;
        let near = self.binary(Op::FloatMultiply, value, reciprocal)?;
        let mut fused = |operands: [ValueId; 3]| {
            self.word(ValueKind::Ternary {
                op: TernaryOp::FusedMultiplyAdd,
                operands,
            })
        };
        let error = fused([near, negative, value])?;
        fused([error, reciprocal, near])
    }

    /// A 16-bit float, or an unsigned one of 11 or 10 bits, in integer operations: no driver
    /// can flush a denormal or change a NaN.
    pub(super) fn small_float(&mut self, bits: ValueId, width: u32) -> Result<ValueId, Error> {
        let signed = width == HALF_BITS;
        let magnitude_bits = width - u32::from(signed);
        let fraction_bits = magnitude_bits - SMALL_EXPONENT_BITS;
        let magnitude = self.with(Op::And, bits, u32::MAX >> (u32::BITS - magnitude_bits))?;
        let exponent = self.with(Op::ShiftRightLogical, magnitude, fraction_bits)?;
        let raised = self.with(Op::ShiftLeft, magnitude, FRACTION_BITS - fraction_bits)?;
        let normal = self.with(Op::Add, raised, REBIAS)?;
        let special = self.with(Op::Add, normal, REBIAS)?;
        let count = self.unary(UnaryOp::UnsignedToFloat, magnitude)?;
        let step = 2.0_f32.powi(SMALL_LEAST - fraction_bits.cast_signed());
        let denormal = self.with(Op::FloatMultiply, count, step.to_bits())?;
        let (one, most) = (self.constant(1)?, self.constant(SMALL_SPECIAL)?);
        let unsigned = Domain::Unsigned;
        let is_special = self.compare_values(unsigned, COMPARE_EQUAL, exponent, most)?;
        let is_denormal = self.compare_values(unsigned, COMPARE_LESS, exponent, one)?;
        let value = self.select(is_special, special, normal)?;
        let value = self.select(is_denormal, denormal, value)?;
        if !signed {
            return Ok(value);
        }
        let moved = self.with(Op::ShiftLeft, bits, HALF_BITS)?;
        let sign = self.with(Op::And, moved, SIGN_BIT)?;
        self.binary(Op::Or, value, sign)
    }
}
