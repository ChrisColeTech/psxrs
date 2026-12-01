/// One-source operations on a 32-bit register word.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum UnaryOp {
    Not,
    UnsignedToFloat,
    SignedToFloat,
    /// 1.0 / x.
    Reciprocal,
    /// 1.0 / sqrt(x).
    ReciprocalSqrt,
    Sqrt,
    /// x - floor(x).
    Fract,
    Floor,
    Ceil,
    Trunc,
    /// Round to nearest, ties to even.
    RoundEven,
    /// 2 to the power x.
    Exp2,
    Log2,
    /// sin(x * 2 pi): the hardware takes its angle in turns.
    SinTurns,
    /// cos(x * 2 pi).
    CosTurns,
    /// Clamp to 0.0..=1.0; NaN becomes 0.0. The VOP3 clamp bit.
    Saturate,
    /// The value after a round trip through a 16-bit float, rounding toward zero.
    QuantizeHalf,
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
    /// The smaller operand; a NaN operand loses to a number.
    FloatMinimum,
    FloatMaximum,
    /// Multiply where a zero operand gives 0.0 whatever the other is (even infinity or NaN).
    LegacyMultiply,
    /// `v_cvt_pkrtz_f16_f32`: two floats as 16-bit floats in one word, left in the low half.
    PackHalf,
}

impl UnaryOp {
    /// Whether the source and result are floats, so VOP3 source and result modifiers apply.
    pub fn is_float(self) -> bool {
        !matches!(
            self,
            Self::Not | Self::UnsignedToFloat | Self::SignedToFloat
        )
    }
}

impl BinaryOp {
    pub fn is_float(self) -> bool {
        matches!(
            self,
            Self::FloatAdd
                | Self::FloatSubtract
                | Self::FloatMultiply
                | Self::FloatMinimum
                | Self::FloatMaximum
                | Self::LegacyMultiply
                | Self::PackHalf
        )
    }
}
