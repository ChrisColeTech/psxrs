//! What each operation computes, on the CPU. Constant folding uses this, and so do the
//! per-instruction tests. Operations whose hardware result is not exactly defined by IEEE-754
//! (reciprocals, roots, exponentials, trigonometry) return `None` and are never folded.

use super::{BinaryOp, UnaryOp};
use crate::constants::SHIFT_MASK;

const HALF_EXPONENT_BIAS: i32 = 15;
const HALF_MANTISSA_BITS: u32 = 10;
const HALF_MAX_FINITE: f32 = 65504.0;

/// A float after conversion to a 16-bit float with rounding toward zero, and back.
fn quantize_half(value: f32) -> f32 {
    if value.is_nan() || value.is_infinite() || value == 0.0 {
        return value;
    }
    let magnitude = value.abs();
    if magnitude > HALF_MAX_FINITE {
        // Rounding toward zero never reaches infinity.
        return HALF_MAX_FINITE.copysign(value);
    }
    // The spacing of 16-bit floats at this magnitude: 2^(exponent - 10), with the exponent held
    // at the smallest normal one (-14) for subnormals.
    let exponent = (magnitude.to_bits() >> 23).cast_signed() - 127;
    let exponent = exponent.max(1 - HALF_EXPONENT_BIAS);
    let step = 2.0_f32.powi(exponent - HALF_MANTISSA_BITS.cast_signed());
    ((magnitude / step).trunc() * step).copysign(value)
}

impl UnaryOp {
    pub fn evaluate(self, value: u32) -> Option<u32> {
        let x = f32::from_bits(value);
        let float = |result: f32| Some(result.to_bits());
        match self {
            Self::Not => Some(!value),
            Self::UnsignedToFloat => float(value as f32),
            Self::SignedToFloat => float(value.cast_signed() as f32),
            Self::Fract => float(x - x.floor()),
            Self::Floor => float(x.floor()),
            Self::Ceil => float(x.ceil()),
            Self::Trunc => float(x.trunc()),
            Self::RoundEven => float(x.round_ties_even()),
            Self::Saturate => float(if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) }),
            Self::QuantizeHalf => float(quantize_half(x)),
            Self::Reciprocal
            | Self::ReciprocalSqrt
            | Self::Sqrt
            | Self::Exp2
            | Self::Log2
            | Self::SinTurns
            | Self::CosTurns => None,
        }
    }
}

impl BinaryOp {
    pub fn evaluate(self, left: u32, right: u32) -> Option<u32> {
        let (a, b) = (f32::from_bits(left), f32::from_bits(right));
        let float = |result: f32| Some(result.to_bits());
        match self {
            Self::And => Some(left & right),
            Self::Or => Some(left | right),
            Self::Xor => Some(left ^ right),
            Self::ShiftLeft => Some(left << (right & SHIFT_MASK)),
            Self::ShiftRightLogical => Some(left >> (right & SHIFT_MASK)),
            Self::ShiftRightArithmetic => {
                Some((left.cast_signed() >> (right & SHIFT_MASK)).cast_unsigned())
            }
            Self::Add => Some(left.wrapping_add(right)),
            Self::FloatAdd => float(a + b),
            Self::FloatSubtract => float(a - b),
            Self::FloatMultiply => float(a * b),
            Self::FloatMinimum => float(a.min(b)),
            Self::FloatMaximum => float(a.max(b)),
            Self::LegacyMultiply => float(if a == 0.0 || b == 0.0 { 0.0 } else { a * b }),
            Self::PackHalf => None,
        }
    }
}
