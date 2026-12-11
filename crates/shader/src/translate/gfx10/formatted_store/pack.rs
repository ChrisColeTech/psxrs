//! A formatted store's element: each of the format's components from its register (0 past
//! the store's channels; channels past the format's components are not stored), converted to
//! the component's field and packed from the element's first bit up (reference-matched: rps5e
//! `ps5gpu/src/shader/memory.rs` `format_store`/`store_element`, `convert.rs`
//! `store_component`, whose rows were measured on the console). The component selects of the
//! V# don't apply to a store.
//!
//! The conversions, all in integer operations so no driver's float modes change them:
//! - `UINT`: the word, at most the field's largest; `SINT`: the word clamped to the field's
//!   range, its low bits.
//! - `UNORM`, `SNORM`: the float's magnitude times the field's largest (`2^w - 1`, or
//!   `2^(w-1) - 1` signed), the exact product rounded to nearest even; 1 and above (and
//!   infinity) the largest; NaN, zero and, for `UNORM`, a negative value 0; `SNORM` negates.
//! - `FLOAT` of 16, 11 or 10 bits: rounded toward zero (`small_float.rs`).
//! - `USCALED`, `SSCALED`: no rule (`None`). rps5e stores them as the normalized ones, which
//!   nothing here confirms.

use super::super::COMPARE_EQUAL;
use crate::constants::{COMPARE_NOT_EQUAL, HALF_BITS};
use crate::model::gfx10::{BufferFormat, NumberFormat};
use crate::model::{BinaryOp as Op, Domain, Error, ValueId};
use crate::translate::Translator;

const GREATER: u8 = 0b100;
/// A 16-bit float's fraction bits.
const HALF_FRACTION: u32 = 10;
const AT_LEAST: u8 = GREATER | COMPARE_EQUAL;
pub(super) const SIGN: u32 = 1 << 31;
const ONE: u32 = 0x3f80_0000;
const INFINITY: u32 = 0x7f80_0000;
pub(super) const FRACTION: u32 = 0x7f_ffff;
pub(super) const IMPLICIT: u32 = 0x80_0000;
/// A small float's exponent bits.
pub(super) const SMALL_EXPONENT_BITS: u32 = 5;

impl Translator<'_> {
    /// The element's dwords (one word for an element under a dword), or `None` for a format with
    /// no rule.
    pub(super) fn packed_element(
        &mut self,
        format: BufferFormat,
        data: &[ValueId],
    ) -> Result<Option<Vec<ValueId>>, Error> {
        let dword = u32::BITS / u8::BITS;
        // An element under a dword is one packed word (`part.rs` stores its bytes); one over
        // a dword is whole dwords.
        if format.bytes() > dword && !format.bytes().is_multiple_of(dword) {
            return Ok(None);
        }
        let zero = self.constant(0)?;
        let mut packed = vec![zero; (format.bytes() / dword).max(1) as usize];
        for component in 0..format.widths.len() {
            let Some((first, width)) = format.component(component) else {
                continue;
            };
            let value = data.get(component).copied().unwrap_or(zero);
            let Some(field) = self.field_of(format.number, width, value)? else {
                return Ok(None);
            };
            let placed = match first % u32::BITS {
                0 => field,
                shift => self.with(Op::ShiftLeft, field, shift)?,
            };
            let word = &mut packed[(first / u32::BITS) as usize];
            *word = self.binary(Op::Or, *word, placed)?;
        }
        Ok(Some(packed))
    }

    /// The `width`-bit field a register value converts to.
    fn field_of(
        &mut self,
        number: NumberFormat,
        width: u32,
        value: ValueId,
    ) -> Result<Option<ValueId>, Error> {
        let mask = u32::MAX >> (u32::BITS - width);
        let field = match number {
            // 32-bit components are UINT, SINT or FLOAT: the register's bits.
            _ if width == u32::BITS => value,
            NumberFormat::Uint => self.with(Op::UnsignedMinimum, value, mask)?,
            NumberFormat::Sint => {
                let most = mask >> 1;
                let held = self.with(Op::SignedMaximum, value, !most)?;
                let held = self.with(Op::SignedMinimum, held, most)?;
                self.with(Op::And, held, mask)?
            }
            NumberFormat::Unorm => self.norm_field(value, mask, false)?,
            NumberFormat::Snorm => {
                let field = self.norm_field(value, mask >> 1, true)?;
                self.with(Op::And, field, mask)?
            }
            NumberFormat::Float => {
                let fraction_bits = match width {
                    HALF_BITS => HALF_FRACTION,
                    _ => width - SMALL_EXPONENT_BITS,
                };
                self.small_float_field(value, fraction_bits)?
            }
            NumberFormat::Uscaled | NumberFormat::Sscaled => return Ok(None),
        };
        Ok(Some(field))
    }

    pub(super) fn at_least(
        &mut self,
        domain: Domain,
        value: ValueId,
        than: u32,
    ) -> Result<ValueId, Error> {
        let than = self.constant(than)?;
        self.compare_values(domain, AT_LEAST, value, than)
    }

    pub(super) fn equals(&mut self, value: ValueId, to: u32) -> Result<ValueId, Error> {
        let to = self.constant(to)?;
        self.compare_values(Domain::Unsigned, COMPARE_EQUAL, value, to)
    }

    /// A float's bits as a `UNORM` field of largest `most`, or the magnitude of an `SNORM` one
    /// negated when the float is negative (`signed`).
    fn norm_field(&mut self, bits: ValueId, most: u32, signed: bool) -> Result<ValueId, Error> {
        let unsigned = Domain::Unsigned;
        let exponent = self.with(Op::ShiftRightLogical, bits, 23)?;
        let exponent = self.with(Op::And, exponent, 0xff)?;
        let fraction = self.with(Op::And, bits, FRACTION)?;
        let mantissa = self.with(Op::Or, fraction, IMPLICIT)?;
        // The product, shifted right by 8 into one word, and whether those 8 bits held any.
        let largest = self.constant(most)?;
        let high = self.binary(Op::MultiplyHighUnsigned, mantissa, largest)?;
        let low = self.binary(Op::Multiply, mantissa, largest)?;
        let high = self.with(Op::ShiftLeft, high, 24)?;
        let middle = self.with(Op::ShiftRightLogical, low, 8)?;
        let product = self.binary(Op::Or, high, middle)?;
        let dropped = self.with(Op::And, low, 0xff)?;
        let zero = self.constant(0)?;
        let sticky = self.compare_values(unsigned, COMPARE_NOT_EQUAL, dropped, zero)?;
        // The value is the product over 2^(150 - exponent): `product` over 2^shift, with
        // shift at least 16 below 1.0; past 32 it is under a half.
        let shift = self.constant(142)?;
        let shift = self.binary(Op::Subtract, shift, exponent)?;
        let tiny = self.at_least(unsigned, shift, 33)?;
        let shift = self.with(Op::UnsignedMinimum, shift, 32)?;
        let past = self.with(Op::Subtract, shift, 16)?;
        let quotient = self.binary(Op::ShiftRightLogical, product, past)?;
        let quotient = self.with(Op::ShiftRightLogical, quotient, 16)?;
        let back = self.with(Op::ShiftLeft, quotient, 16)?;
        let back = self.binary(Op::ShiftLeft, back, past)?;
        let remainder = self.binary(Op::Subtract, product, back)?;
        let half = self.constant(1 << 15)?;
        let half = self.binary(Op::ShiftLeft, half, past)?;
        let above = self.compare_values(unsigned, GREATER, remainder, half)?;
        let tie = self.compare_values(unsigned, COMPARE_EQUAL, remainder, half)?;
        let odd = self.with(Op::And, quotient, 1)?;
        let odd = self.compare_values(unsigned, COMPARE_NOT_EQUAL, odd, zero)?;
        let breaks = self.or(sticky, odd)?;
        let tie_up = self.and(tie, breaks)?;
        let up = self.or(above, tie_up)?;
        let one = self.constant(1)?;
        let step = self.select(up, one, zero)?;
        let rounded = self.binary(Op::Add, quotient, step)?;
        let mut result = self.select(tiny, zero, rounded)?;
        let magnitude = self.with(Op::And, bits, !SIGN)?;
        let whole = self.at_least(unsigned, magnitude, ONE)?;
        result = self.select(whole, largest, result)?;
        let nothing = self.equals(magnitude, 0)?;
        let infinity = self.constant(INFINITY)?;
        let nan = self.compare_values(unsigned, GREATER, magnitude, infinity)?;
        let negative = self.at_least(unsigned, bits, SIGN)?;
        let mut none = self.or(nothing, nan)?;
        if !signed {
            none = self.or(none, negative)?;
        }
        result = self.select(none, zero, result)?;
        if signed {
            let negated = self.binary(Op::Subtract, zero, result)?;
            result = self.select(negative, negated, result)?;
        }
        Ok(result)
    }
}
