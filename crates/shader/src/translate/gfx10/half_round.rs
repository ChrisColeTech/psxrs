//! 16-bit float results, rounded as the console rounds them: once, to nearest, ties to
//! even, keeping denormals (the programs' float mode, `model/agc_entry.rs`). Vulkan leaves a
//! conversion's rounding to the device, so it is done here in integer operations.
//!
//! A result computed in 32 bits is rounded twice. For a sum, difference or product of 16-bit
//! floats that changes nothing (24 >= 2 * 11 + 2 bits); for a multiply-add it can, so the
//! rounding takes what the 32-bit result lost: its sign decides a tie the 32-bit result
//! landed on (rps5e's measured `v_fma_mixlo_f16` rows, `tests/vectors/valu_mix_rounding.rs`,
//! round the exact product-sum once).

use super::{COMPARE_EQUAL, COMPARE_GREATER};
use crate::constants::{COMPARE_LESS, SIGN_BIT};
use crate::model::{BinaryOp as Op, Domain, Error, TernaryOp, UnaryOp, ValueId, ValueKind};
use crate::translate::Translator;

const MAGNITUDE: u32 = 0x7fff_ffff;
const HALF_SIGN_SHIFT: u32 = 16;
const HALF_SIGN: u32 = 0x8000;
/// The exponent bias's difference, in place, and the fraction bits a 16-bit float drops.
const REBIAS: u32 = (127 - 15) << 23;
const DROPPED: u32 = 13;
const DROPPED_MASK: u32 = 0x1fff;
const TIE: u32 = 0x1000;
const BELOW_TIE: u32 = 0x0fff;
/// 2^-14 as a float's bits (the smallest normal 16-bit float), 2^24, infinity.
const SMALLEST_NORMAL: u32 = 0x3880_0000;
const DENORMAL_SCALE: u32 = 0x4b80_0000;
const INFINITE: u32 = 0x7f80_0000;
const HALF_INFINITE: u32 = 0x7c00;
const HALF_QUIET: u32 = 0x7e00;
const HALF_FRACTION: u32 = 0x3ff;
/// 2^-60 as a float's bits.
const TINY_PRODUCT: u32 = 0x2180_0000;

impl Translator<'_> {
    /// The float as a 16-bit float's bits in the low half. `lost` is what the exact value
    /// is more than `value` by (any float of that sign), or `None` when it is `value`.
    pub(super) fn half_nearest(
        &mut self,
        value: ValueId,
        lost: Option<ValueId>,
    ) -> Result<ValueId, Error> {
        let sign = self.with(Op::ShiftRightLogical, value, HALF_SIGN_SHIFT)?;
        let sign = self.with(Op::And, sign, HALF_SIGN)?;
        let magnitude = self.with(Op::And, value, MAGNITUDE)?;
        // Whether the exact magnitude is above or below this one.
        let (up, down) = match lost {
            Some(lost) => {
                let signs = self.with(Op::And, value, SIGN_BIT)?;
                let away = self.binary(Op::Xor, lost, signs)?;
                let zero = self.constant(0)?;
                let up = self.compare_values(Domain::Float, COMPARE_GREATER, away, zero)?;
                let down = self.compare_values(Domain::Float, COMPARE_LESS, away, zero)?;
                (Some(up), Some(down))
            }
            None => (None, None),
        };
        let normal = self.normal_half(magnitude, up, down)?;
        let denormal = self.denormal_half(magnitude, up, down)?;
        let limit = self.constant(SMALLEST_NORMAL)?;
        let small = self.compare_values(Domain::Unsigned, COMPARE_LESS, magnitude, limit)?;
        let half = self.select(small, denormal, normal)?;
        // A NaN stays one, quiet, with the top of its payload.
        let infinite = self.constant(INFINITE)?;
        let nan = self.compare_values(Domain::Unsigned, COMPARE_GREATER, magnitude, infinite)?;
        let payload = self.with(Op::ShiftRightLogical, magnitude, DROPPED)?;
        let payload = self.with(Op::And, payload, HALF_FRACTION)?;
        let quiet = self.with(Op::Or, payload, HALF_QUIET)?;
        let half = self.select(nan, quiet, half)?;
        self.binary(Op::Or, sign, half)
    }

    /// A magnitude of at least 2^-14: the exponent rebiased, rounded on the dropped bits; a
    /// carry past the largest finite value is infinity.
    fn normal_half(
        &mut self,
        magnitude: ValueId,
        up: Option<ValueId>,
        down: Option<ValueId>,
    ) -> Result<ValueId, Error> {
        let moved = self.with(Op::Subtract, magnitude, REBIAS)?;
        let kept = self.with(Op::ShiftRightLogical, moved, DROPPED)?;
        let odd = self.with(Op::And, kept, 1)?;
        let mut bias = self.with(Op::Add, odd, BELOW_TIE)?;
        if let (Some(up), Some(down)) = (up, down) {
            let dropped = self.with(Op::And, moved, DROPPED_MASK)?;
            let tie = self.constant(TIE)?;
            let at_tie = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, dropped, tie)?;
            let (raise, lower) = (self.and(at_tie, up)?, self.and(at_tie, down)?);
            let zero = self.constant(0)?;
            bias = self.select(raise, tie, bias)?;
            bias = self.select(lower, zero, bias)?;
        }
        let rounded = self.binary(Op::Add, moved, bias)?;
        let half = self.with(Op::ShiftRightLogical, rounded, DROPPED)?;
        self.with(Op::UnsignedMinimum, half, HALF_INFINITE)
    }

    /// A magnitude below 2^-14 counts steps of 2^-24, rounded to the nearest whole step.
    fn denormal_half(
        &mut self,
        magnitude: ValueId,
        up: Option<ValueId>,
        down: Option<ValueId>,
    ) -> Result<ValueId, Error> {
        let steps = self.with(Op::FloatMultiply, magnitude, DENORMAL_SCALE)?;
        let mut rounded = self.unary(UnaryOp::RoundEven, steps)?;
        if let (Some(up), Some(down)) = (up, down) {
            let floor = self.unary(UnaryOp::Floor, steps)?;
            let next = self.with(Op::FloatAdd, floor, 1.0_f32.to_bits())?;
            let fraction = self.binary(Op::FloatSubtract, steps, floor)?;
            let half = self.constant(0.5_f32.to_bits())?;
            let at_tie = self.compare_values(Domain::Float, COMPARE_EQUAL, fraction, half)?;
            let (raise, lower) = (self.and(at_tie, up)?, self.and(at_tie, down)?);
            rounded = self.select(lower, floor, rounded)?;
            rounded = self.select(raise, next, rounded)?;
        }
        self.unary(UnaryOp::FloatToUnsigned, rounded)
    }

    /// a * b + c rounded once to a float, and what the exact value is more by: Boldo and
    /// Muller's `ErrFma`, whose remainder is two floats; their sum's sign is the exact one's.
    pub(super) fn fused_with_loss(
        &mut self,
        [a, b, c]: [ValueId; 3],
    ) -> Result<(ValueId, ValueId), Error> {
        let fused = |this: &mut Self, operands| {
            let op = TernaryOp::FusedMultiplyAdd;
            this.word(ValueKind::Ternary { op, operands })
        };
        let sum = fused(self, [a, b, c])?;
        let product = self.binary(Op::FloatMultiply, a, b)?;
        let negated = self.with(Op::Xor, product, SIGN_BIT)?;
        let product_error = fused(self, [a, b, negated])?;
        let (high, low) = self.two_sum(c, product_error)?;
        let (top, rest) = self.two_sum(product, high)?;
        let above = self.binary(Op::FloatSubtract, top, sum)?;
        let above = self.binary(Op::FloatAdd, above, rest)?;
        let lost = self.binary(Op::FloatAdd, above, low)?;
        let lost = self.tiny_product_loss([a, b], product, lost)?;
        Ok((sum, lost))
    }

    /// A device may flush a denormal product or remainder to zero, which loses a tie-breaker
    /// the console keeps (its rows round 1 + 2^-11 plus 2^-130 up). A product below 2^-60 is
    /// far below half a step of any sum it can break a tie of (ties of 16-bit floats are
    /// 2^-25 or more apart), so the sum is the addend and what it lost is the product: its
    /// sign, or nothing when a factor is zero.
    fn tiny_product_loss(
        &mut self,
        [a, b]: [ValueId; 2],
        product: ValueId,
        lost: ValueId,
    ) -> Result<ValueId, Error> {
        let magnitude = self.with(Op::And, product, MAGNITUDE)?;
        let limit = self.constant(TINY_PRODUCT)?;
        let tiny = self.compare_values(Domain::Unsigned, COMPARE_LESS, magnitude, limit)?;
        let zero = self.constant(0)?;
        let [first, second] = [a, b].map(|factor| self.with(Op::And, factor, MAGNITUDE));
        let first = self.compare_values(Domain::Unsigned, COMPARE_GREATER, first?, zero)?;
        let second = self.compare_values(Domain::Unsigned, COMPARE_GREATER, second?, zero)?;
        let nonzero = self.and(first, second)?;
        let signs = self.binary(Op::Xor, a, b)?;
        let sign = self.with(Op::And, signs, SIGN_BIT)?;
        let one = self.with(Op::Or, sign, 1.0_f32.to_bits())?;
        let product_lost = self.select(nonzero, one, zero)?;
        self.select(tiny, product_lost, lost)
    }

    /// x + y rounded, and its rounding error exactly (Knuth's two-sum).
    fn two_sum(&mut self, x: ValueId, y: ValueId) -> Result<(ValueId, ValueId), Error> {
        let sum = self.binary(Op::FloatAdd, x, y)?;
        let y_part = self.binary(Op::FloatSubtract, sum, x)?;
        let x_part = self.binary(Op::FloatSubtract, sum, y_part)?;
        let x_error = self.binary(Op::FloatSubtract, x, x_part)?;
        let y_error = self.binary(Op::FloatSubtract, y, y_part)?;
        let error = self.binary(Op::FloatAdd, x_error, y_error)?;
        Ok((sum, error))
    }
}
