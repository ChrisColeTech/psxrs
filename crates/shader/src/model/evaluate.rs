//! What each operation computes, on the CPU. Constant folding uses this, and so do the
//! per-instruction tests. Operations whose hardware result is not exactly defined by IEEE-754
//! (reciprocals, roots, exponentials, trigonometry) return `None` and are never folded.

use super::{BinaryOp, Domain, LogicOp, TernaryOp, UnaryOp};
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

/// The value of a 16-bit float.
fn half_to_float(half: u16) -> f32 {
    let exponent = i32::from((half >> HALF_MANTISSA_BITS) & 0x1f);
    let mantissa = f32::from(half & 0x3ff);
    let magnitude = match exponent {
        0 => mantissa * 2.0_f32.powi(1 - HALF_EXPONENT_BIAS - HALF_MANTISSA_BITS.cast_signed()),
        31 if mantissa == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + mantissa / 1024.0) * 2.0_f32.powi(exponent - HALF_EXPONENT_BIAS),
    };
    if half & 0x8000 == 0 {
        magnitude
    } else {
        -magnitude
    }
}

impl TernaryOp {
    pub fn evaluate(self, [a, b, c]: [u32; 3]) -> Option<u32> {
        let float = f32::from_bits;
        match self {
            Self::FusedMultiplyAdd => Some(float(a).mul_add(float(b), float(c)).to_bits()),
        }
    }
}

impl UnaryOp {
    pub fn evaluate(self, value: u32) -> Option<u32> {
        let x = f32::from_bits(value);
        let float = |result: f32| Some(result.to_bits());
        match self {
            Self::Not => Some(!value),
            Self::UnsignedToFloat => float(value as f32),
            Self::SignedToFloat => float(value.cast_signed() as f32),
            // Rust's float-to-integer casts saturate and turn NaN into 0, as the hardware does.
            Self::FloatToSigned => Some((x as i32).cast_unsigned()),
            Self::FloatToUnsigned => Some(x as u32),
            Self::BitCount => Some(value.count_ones()),
            Self::BitReverse => Some(value.reverse_bits()),
            Self::HalfToFloat => float(half_to_float(value as u16)),
            Self::Fract => float(x - x.floor()),
            Self::Floor => float(x.floor()),
            Self::Ceil => float(x.ceil()),
            Self::Trunc => float(x.trunc()),
            Self::RoundEven => float(x.round_ties_even()),
            Self::Saturate => float(if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) }),
            Self::QuantizeHalf => float(quantize_half(x)),
            Self::FloatToHalf
            | Self::Reciprocal
            | Self::ReciprocalSqrt
            | Self::Sqrt
            | Self::Exp2
            | Self::Log2
            | Self::SinTurns
            | Self::CosTurns => None,
        }
    }
}

impl Domain {
    /// The compare `mask` selects: bit 0 less, bit 1 equal, bit 2 greater, bit 3 unordered.
    pub fn compare(self, mask: u8, left: u32, right: u32) -> bool {
        use std::cmp::Ordering;
        let ordering = match self {
            Self::Float => f32::from_bits(left).partial_cmp(&f32::from_bits(right)),
            Self::Signed => Some(left.cast_signed().cmp(&right.cast_signed())),
            Self::Unsigned => Some(left.cmp(&right)),
        };
        let bit = match ordering {
            Some(Ordering::Less) => 0,
            Some(Ordering::Equal) => 1,
            Some(Ordering::Greater) => 2,
            None => 3,
        };
        mask & (1 << bit) != 0
    }
}

impl LogicOp {
    pub fn evaluate(self, left: bool, right: bool) -> bool {
        match self {
            Self::And => left && right,
            Self::Or => left || right,
            Self::Xor => left != right,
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
            Self::Subtract => Some(left.wrapping_sub(right)),
            Self::Multiply => Some(left.wrapping_mul(right)),
            Self::MultiplyHighUnsigned => Some(((u64::from(left) * u64::from(right)) >> 32) as u32),
            Self::MultiplyHighSigned => {
                let product = i64::from(left.cast_signed()) * i64::from(right.cast_signed());
                Some((product >> 32) as u32)
            }
            Self::SignedMinimum => Some(left.cast_signed().min(right.cast_signed()) as u32),
            Self::SignedMaximum => Some(left.cast_signed().max(right.cast_signed()) as u32),
            Self::UnsignedMinimum => Some(left.min(right)),
            Self::UnsignedMaximum => Some(left.max(right)),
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
