/// An operation over the invocations of a subgroup that compute it here: a word's OR, a lane
/// bit that holds in any of them, a word's unsigned maximum; and a lane bit that holds in any
/// invocation of a compute wave of 64, the two subgroups of 32 it runs as (`wave_vote.rs`).
/// `Lane(n)` is a word as lane `n` of the invocation's wave has it, the same in every lane of
/// the wave (`v_readlane_b32`, `translate/gfx10/lane_slots.rs`). `AnyInGroup` is a lane bit
/// that holds in any invocation of the workgroup (`group_vote.rs`): what makes a loop turn as
/// often in every invocation (`translate/shared_loops.rs`). `OtherHalf` is a word as the
/// invocation at the same subgroup lane in the other half of a compute wave of 64 has it
/// (`wave_vote.rs` `other_half`; `translate/atomic_order.rs`).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SubgroupOp {
    Or,
    Any,
    UnsignedMaximum,
    AnyInWave,
    /// Whether any thread of the group has the bit (a loop that turns until none does).
    AnyInGroup,
    Lane(u8),
    OtherHalf,
}

impl SubgroupOp {
    /// Whether it is a vote: a lane bit from lane bits.
    pub fn is_vote(self) -> bool {
        matches!(self, Self::Any | Self::AnyInWave | Self::AnyInGroup)
    }
}

/// One-source operations on a 32-bit register word.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum UnaryOp {
    Not,
    UnsignedToFloat,
    SignedToFloat,
    /// Float to signed integer, toward zero; out of range saturates and NaN gives 0.
    FloatToSigned,
    /// Float to unsigned integer, toward zero; out of range saturates and NaN gives 0.
    FloatToUnsigned,
    /// The number of set bits.
    BitCount,
    BitReverse,
    /// The low 16 bits read as a 16-bit float.
    HalfToFloat,
    /// The float as a 16-bit float in the low 16 bits, rounded to nearest even.
    FloatToHalf,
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
    Subtract,
    /// The low 32 bits of the product, the same for signed and unsigned operands.
    Multiply,
    /// `left / right` unsigned. A zero divisor has no fold (`OpUDiv` leaves it undefined).
    UnsignedDivide,
    /// The high 32 bits of the 64-bit unsigned product.
    MultiplyHighUnsigned,
    /// The high 32 bits of the 64-bit signed product.
    MultiplyHighSigned,
    SignedMinimum,
    SignedMaximum,
    UnsignedMinimum,
    UnsignedMaximum,
    FloatAdd,
    FloatSubtract,
    FloatMultiply,
    /// `left / right` as floats (one rounding, no contraction).
    FloatDivide,
    /// The smaller operand; a NaN operand loses to a number.
    FloatMinimum,
    FloatMaximum,
    /// Multiply where a zero operand gives 0.0 whatever the other is (even infinity or NaN).
    LegacyMultiply,
}

/// Three-source operations.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TernaryOp {
    /// a * b + c with one rounding.
    FusedMultiplyAdd,
}

/// What an `Operation::Shared` does to its dword: replace it, or one atomic update with the
/// value.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SharedOp {
    Store,
    Add,
    Subtract,
    SignedMinimum,
    SignedMaximum,
    UnsignedMinimum,
    UnsignedMaximum,
    And,
    Or,
    Xor,
    Exchange,
    /// The word becomes the value where it equals the comparand, and stays otherwise.
    CompareSwap,
}

/// How a compare reads its two words.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Domain {
    Float,
    Signed,
    Unsigned,
}

/// Operations on lane bits.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum LogicOp {
    And,
    Or,
    Xor,
}

impl UnaryOp {
    /// Whether the source is a float, so the VOP3 source modifiers apply.
    pub fn takes_float(self) -> bool {
        !matches!(
            self,
            Self::Not
                | Self::UnsignedToFloat
                | Self::SignedToFloat
                | Self::BitCount
                | Self::BitReverse
                | Self::HalfToFloat
        )
    }

    /// Whether the result is a float, so the VOP3 result modifiers apply.
    pub fn gives_float(self) -> bool {
        !matches!(
            self,
            Self::Not
                | Self::FloatToSigned
                | Self::FloatToUnsigned
                | Self::BitCount
                | Self::BitReverse
                | Self::FloatToHalf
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
                | Self::FloatDivide
                | Self::FloatMinimum
                | Self::FloatMaximum
                | Self::LegacyMultiply
        )
    }
}
