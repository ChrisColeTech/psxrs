//! A formatted store's `FLOAT` component of 16, 11 or 10 bits (`pack.rs`): the float rounded
//! toward zero; a finite value past the largest is the largest finite one, infinity stays,
//! NaN keeps its top fraction bits (or 1); the unsigned widths store a negative number as 0.

use super::pack::{FRACTION, IMPLICIT, SIGN, SMALL_EXPONENT_BITS};
use crate::model::{BinaryOp as Op, Domain, Error, ValueId};
use crate::translate::Translator;

/// The float exponent bias less a small float's.
const REBIAS: u32 = 127 - 15;
/// A small float's exponent of infinity and NaN.
const SPECIAL: u32 = 31;

impl Translator<'_> {
    /// A float's bits as a small float of `fraction_bits` fraction bits: 10 (16 bits,
    /// signed), 6 or 5 (11 or 10 bits, unsigned).
    pub(super) fn small_float_field(
        &mut self,
        bits: ValueId,
        fraction_bits: u32,
    ) -> Result<ValueId, Error> {
        let signed = fraction_bits == 10;
        let (unsigned, sign_domain) = (Domain::Unsigned, Domain::Signed);
        let exponent = self.with(Op::ShiftRightLogical, bits, 23)?;
        let exponent = self.with(Op::And, exponent, 0xff)?;
        let fraction = self.with(Op::And, bits, FRACTION)?;
        let top = self.with(Op::ShiftRightLogical, fraction, 23 - fraction_bits)?;
        let biased = self.with(Op::Subtract, exponent, REBIAS)?;
        let zero = self.constant(0)?;
        // Below the smallest subnormal: 0; then subnormal, normal, past the largest.
        let subnormal = self.at_least(sign_domain, biased, fraction_bits.wrapping_neg())?;
        let normal = self.at_least(sign_domain, biased, 1)?;
        let overflow = self.at_least(sign_domain, biased, SPECIAL)?;
        let full = self.with(Op::Or, fraction, IMPLICIT)?;
        let shift = self.constant(24 - fraction_bits)?;
        let shift = self.binary(Op::Subtract, shift, biased)?;
        let shift = self.with(Op::UnsignedMinimum, shift, 31)?;
        let small = self.binary(Op::ShiftRightLogical, full, shift)?;
        let raised = self.with(Op::ShiftLeft, biased, fraction_bits)?;
        let regular = self.binary(Op::Or, raised, top)?;
        let largest = self.constant((SPECIAL << fraction_bits) - 1)?;
        let mut magnitude = self.select(subnormal, small, zero)?;
        magnitude = self.select(normal, regular, magnitude)?;
        magnitude = self.select(overflow, largest, magnitude)?;
        // Infinity, or NaN with its top fraction bits, or 1 when those are all 0.
        let special = self.equals(exponent, 0xff)?;
        let top_empty = self.equals(top, 0)?;
        let some = self.equals(fraction, 0)?;
        let some = self.not(some)?;
        let low_nan = self.and(top_empty, some)?;
        let one = self.constant(1)?;
        let payload = self.select(low_nan, one, top)?;
        let infinity = self.with(Op::Or, payload, SPECIAL << fraction_bits)?;
        magnitude = self.select(special, infinity, magnitude)?;
        let negative = self.at_least(unsigned, bits, SIGN)?;
        if signed {
            let sign = self.constant(1 << (SMALL_EXPONENT_BITS + fraction_bits))?;
            let sign = self.select(negative, sign, zero)?;
            return self.binary(Op::Or, magnitude, sign);
        }
        let nan = self.and(special, some)?;
        let number = self.not(nan)?;
        let cleared = self.and(negative, number)?;
        self.select(cleared, zero, magnitude)
    }
}
