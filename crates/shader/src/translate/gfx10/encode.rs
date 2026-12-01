//! One register component as a format stores it.

use super::{COMPARE_EQUAL, COMPARE_GREATER};
use crate::constants::gfx10::FIELD_BUFFER_SHAPE;
use crate::constants::{COMPARE_LESS, COMPARE_NOT_EQUAL, HALF_BITS, SIGN_BIT};
use crate::model::gfx10::{BufferFormat, NumberFormat};
use crate::model::{BinaryOp as Op, Domain, Error, Instruction, ValueId};
use crate::translate::Translator;

const AT_LEAST: u8 = COMPARE_EQUAL | COMPARE_GREATER;
const MAGNITUDE: u32 = !SIGN_BIT;
const FRACTION_BITS: u32 = 23;
const FRACTION: u32 = (1 << FRACTION_BITS) - 1;
const LEADING_ONE: u32 = 1 << FRACTION_BITS;
/// A 32-bit float's exponent of all ones, and how much smaller a small float's bias is.
const SPECIAL: u32 = 0xff;
const REBIAS: u32 = 127 - 15;
/// A small float's exponent of all ones.
const SMALL_SPECIAL: u32 = 31;
/// The narrowest SNORM component whose store the references agree on.
const LEAST_SNORM_BITS: u32 = 8;

impl Translator<'_> {
    /// `value` as component `component` of `format`, in the low bits of a word. No other bit
    /// is set.
    pub(super) fn encoded(
        &mut self,
        instruction: &Instruction,
        format: BufferFormat,
        component: usize,
        value: ValueId,
    ) -> Result<ValueId, Error> {
        let missing = || Error::InvalidIr(format!("{format:?} has no component {component}"));
        let (_, width) = format.component(component).ok_or_else(missing)?;
        let mask = u32::MAX >> (u32::BITS - width);
        let limit = mask >> 1;
        match format.number {
            _ if width == u32::BITS => Ok(value),
            NumberFormat::Uint => self.with(Op::UnsignedMinimum, value, mask),
            NumberFormat::Sint => {
                let raised = self.with(Op::SignedMaximum, value, !limit)?;
                let held = self.with(Op::SignedMinimum, raised, limit)?;
                self.with(Op::And, held, mask)
            }
            // A scaled format stores the same bits as the normalized one.
            NumberFormat::Unorm | NumberFormat::Uscaled => {
                self.normalized_integer(value, 0.0, mask as f32)
            }
            NumberFormat::Snorm | NumberFormat::Sscaled if width < LEAST_SNORM_BITS => {
                let reason = format!(
                    "a {width}-bit {:?} component is stored differently by the references",
                    format.number
                );
                Err(self.error(instruction, FIELD_BUFFER_SHAPE, reason))
            }
            NumberFormat::Snorm | NumberFormat::Sscaled => {
                let integer = self.normalized_integer(value, -1.0, limit as f32)?;
                self.with(Op::And, integer, mask)
            }
            NumberFormat::Float => self.small_float_toward_zero(value, width),
        }
    }

    /// The float as a 16-bit one, or an unsigned one of 11 or 10 bits, on the side of zero.
    /// A number too large gives the largest one. NaN keeps the top of its fraction, or gets
    /// its lowest bit when that is 0. An unsigned float has no negative numbers: they are 0.
    fn small_float_toward_zero(&mut self, value: ValueId, width: u32) -> Result<ValueId, Error> {
        let unsigned = Domain::Unsigned;
        let signed = width == HALF_BITS;
        let fraction_bits = width - u32::from(signed) - SMALL_SPECIAL.count_ones();
        let dropped = FRACTION_BITS - fraction_bits;
        let infinity = SMALL_SPECIAL << fraction_bits;
        let (zero, one) = (self.constant(0)?, self.constant(1)?);
        let magnitude = self.with(Op::And, value, MAGNITUDE)?;
        let exponent = self.with(Op::ShiftRightLogical, magnitude, FRACTION_BITS)?;
        let fraction = self.with(Op::And, magnitude, FRACTION)?;
        let top = self.with(Op::ShiftRightLogical, fraction, dropped)?;
        // The same exponent, with another bias, and the top of the fraction.
        let normal = self.with(Op::ShiftRightLogical, magnitude, dropped)?;
        let normal = self.with(Op::Subtract, normal, REBIAS << fraction_bits)?;
        // Below the least normal exponent, the whole fraction counts the smallest steps. From
        // a shift of 24 on there is none left.
        let whole = self.with(Op::Or, fraction, LEADING_ONE)?;
        let base = self.constant(REBIAS + 1 + dropped)?;
        let shift = self.binary(Op::Subtract, base, exponent)?;
        let shift = self.with(Op::UnsignedMinimum, shift, u32::BITS - 1)?;
        let denormal = self.binary(Op::ShiftRightLogical, whole, shift)?;
        let least = self.constant(REBIAS + 1)?;
        let is_denormal = self.compare_values(unsigned, COMPARE_LESS, exponent, least)?;
        let number = self.select(is_denormal, denormal, normal)?;
        let over = self.constant(REBIAS + SMALL_SPECIAL)?;
        let is_over = self.compare_values(unsigned, AT_LEAST, exponent, over)?;
        let largest = self.constant(infinity - 1)?;
        let number = self.select(is_over, largest, number)?;
        let has_fraction = self.compare_values(unsigned, COMPARE_NOT_EQUAL, fraction, zero)?;
        let has_top = self.compare_values(unsigned, COMPARE_NOT_EQUAL, top, zero)?;
        let quiet = self.select(has_fraction, one, zero)?;
        let payload = self.select(has_top, top, quiet)?;
        let special = self.with(Op::Or, payload, infinity)?;
        let all_ones = self.constant(SPECIAL)?;
        let is_special = self.compare_values(unsigned, COMPARE_EQUAL, exponent, all_ones)?;
        let number = self.select(is_special, special, number)?;
        let sign = self.with(Op::ShiftRightLogical, value, SIGN_BIT.trailing_zeros())?;
        if signed {
            let sign = self.with(Op::ShiftLeft, sign, width - 1)?;
            return self.binary(Op::Or, number, sign);
        }
        let negative = self.compare_values(unsigned, COMPARE_NOT_EQUAL, sign, zero)?;
        let is_nan = self.and(is_special, has_fraction)?;
        let is_number = self.not(is_nan)?;
        let is_lost = self.and(negative, is_number)?;
        self.select(is_lost, zero, number)
    }
}
