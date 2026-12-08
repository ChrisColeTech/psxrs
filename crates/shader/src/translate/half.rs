//! `v_cvt_pkrtz_f16_f32`, the same on gfx7 and gfx10, in integer operations. SPIR-V's conversions to 16-bit floats leave
//! the rounding to the driver, and make a value that is too large an infinity, where this
//! instruction rounds toward zero and stops at the largest finite value.

use crate::constants::{COMPARE_LESS, HALF_BITS};
use crate::model::{BinaryOp as Op, Domain, Error, ValueId};
use crate::translate::Translator;

#[path = "packed_norm.rs"]
mod norm;

const MAGNITUDE: u32 = 0x7fff_ffff;
const HALF_SIGN: u32 = 0x8000;
const FRACTION: u32 = 0x007f_ffff;
const LEADING_ONE: u32 = 0x0080_0000;
const EXPONENT_SHIFT: u32 = 23;
/// The fraction bits a 16-bit float drops, and what its exponent is smaller by, in place.
const DROPPED_BITS: u32 = 13;
const REBIAS: u32 = (127 - 15) << 10;
/// A fraction shifted right by this less the exponent counts the smallest 16-bit floats.
const SMALL_SHIFT: u32 = 126;
const LARGEST_SHIFT: u32 = 31;
/// Magnitudes as their bits: 2^-14, below which a 16-bit float is denormal, 2^16, infinity
/// and the first NaN.
const SMALL: u32 = 0x3880_0000;
const LARGE: u32 = 0x4780_0000;
const INFINITE: u32 = 0x7f80_0000;
const NOT_A_NUMBER: u32 = 0x7f80_0001;
/// The largest finite 16-bit float, infinity and a NaN.
const HALF_LARGEST: u32 = 0x7bff;
const HALF_INFINITE: u32 = 0x7c00;
const HALF_NOT_A_NUMBER: u32 = 0x7e00;

impl Translator<'_> {
    /// `value op constant`.
    pub(super) fn with(&mut self, op: Op, value: ValueId, constant: u32) -> Result<ValueId, Error> {
        let constant = self.constant(constant)?;
        self.binary(op, value, constant)
    }

    /// Two floats as 16-bit floats in one word, the first one in the low half.
    pub(super) fn packed_halves(&mut self, [low, high]: [ValueId; 2]) -> Result<ValueId, Error> {
        let (low, high) = (self.half_toward_zero(low)?, self.half_toward_zero(high)?);
        let high = self.with(Op::ShiftLeft, high, HALF_BITS)?;
        self.binary(Op::Or, low, high)
    }

    /// The float as the 16 bits of the nearest 16-bit float on the side of zero.
    fn half_toward_zero(&mut self, value: ValueId) -> Result<ValueId, Error> {
        let sign = self.with(Op::ShiftRightLogical, value, HALF_BITS)?;
        let sign = self.with(Op::And, sign, HALF_SIGN)?;
        let magnitude = self.with(Op::And, value, MAGNITUDE)?;
        // The same exponent, with another bias, and the top of the fraction.
        let normal = self.with(Op::ShiftRightLogical, magnitude, DROPPED_BITS)?;
        let mut half = self.with(Op::Subtract, normal, REBIAS)?;
        // A denormal result counts its smallest steps. A value with no step left shifts out.
        let exponent = self.with(Op::ShiftRightLogical, magnitude, EXPONENT_SHIFT)?;
        let fraction = self.with(Op::And, magnitude, FRACTION)?;
        let fraction = self.with(Op::Or, fraction, LEADING_ONE)?;
        let base = self.constant(SMALL_SHIFT)?;
        let shift = self.binary(Op::Subtract, base, exponent)?;
        let shift = self.with(Op::UnsignedMinimum, shift, LARGEST_SHIFT)?;
        let denormal = self.binary(Op::ShiftRightLogical, fraction, shift)?;
        let limit = self.constant(SMALL)?;
        let small = self.compare_values(Domain::Unsigned, COMPARE_LESS, magnitude, limit)?;
        half = self.select(small, denormal, half)?;
        for (first, result) in [
            (LARGE, HALF_LARGEST),
            (INFINITE, HALF_INFINITE),
            (NOT_A_NUMBER, HALF_NOT_A_NUMBER),
        ] {
            let (first, result) = (self.constant(first)?, self.constant(result)?);
            let below = self.compare_values(Domain::Unsigned, COMPARE_LESS, magnitude, first)?;
            half = self.select(below, half, result)?;
        }
        self.binary(Op::Or, sign, half)
    }
}
