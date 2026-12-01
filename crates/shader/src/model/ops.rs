use crate::constants::SHIFT_MASK;

/// One-source operations on a 32-bit register word.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum UnaryOp {
    Not,
    UnsignedToFloat,
    SignedToFloat,
}

/// Two-source operations on 32-bit register words. Shifts use the low five bits of the amount,
/// as the hardware does; float operations read both words as IEEE-754 binary32.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BinaryOp {
    And,
    Or,
    Xor,
    ShiftLeft,
    ShiftRightLogical,
    ShiftRightArithmetic,
    Add,
    FloatAdd,
    FloatSubtract,
    FloatMultiply,
}

impl UnaryOp {
    pub fn evaluate(self, value: u32) -> u32 {
        match self {
            Self::Not => !value,
            Self::UnsignedToFloat => (value as f32).to_bits(),
            Self::SignedToFloat => (value.cast_signed() as f32).to_bits(),
        }
    }
}

impl BinaryOp {
    pub fn evaluate(self, left: u32, right: u32) -> u32 {
        let float = |operation: fn(f32, f32) -> f32| {
            operation(f32::from_bits(left), f32::from_bits(right)).to_bits()
        };
        match self {
            Self::And => left & right,
            Self::Or => left | right,
            Self::Xor => left ^ right,
            Self::ShiftLeft => left << (right & SHIFT_MASK),
            Self::ShiftRightLogical => left >> (right & SHIFT_MASK),
            Self::ShiftRightArithmetic => {
                (left.cast_signed() >> (right & SHIFT_MASK)).cast_unsigned()
            }
            Self::Add => left.wrapping_add(right),
            Self::FloatAdd => float(|a, b| a + b),
            Self::FloatSubtract => float(|a, b| a - b),
            Self::FloatMultiply => float(|a, b| a * b),
        }
    }

    pub fn is_float(self) -> bool {
        matches!(
            self,
            Self::FloatAdd | Self::FloatSubtract | Self::FloatMultiply
        )
    }
}
