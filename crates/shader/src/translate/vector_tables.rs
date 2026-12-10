//! Vector opcodes that map straight onto IR operations.

use crate::constants::opcodes::vop;
use crate::model::{BinaryOp, UnaryOp};

/// Two-source opcodes that are one IR operation. `true` marks the reversed forms, which take
/// their operands as (source 1, source 0).
pub(super) const BINARY: [(u16, BinaryOp, bool); 23] = [
    (vop::V_MIN_I32, BinaryOp::SignedMinimum, false),
    (vop::V_MAX_I32, BinaryOp::SignedMaximum, false),
    (vop::V_MIN_U32, BinaryOp::UnsignedMinimum, false),
    (vop::V_MAX_U32, BinaryOp::UnsignedMaximum, false),
    (vop::V_MUL_LO_U32, BinaryOp::Multiply, false),
    (vop::V_MUL_LO_I32, BinaryOp::Multiply, false),
    (vop::V_MUL_HI_U32, BinaryOp::MultiplyHighUnsigned, false),
    (vop::V_ADD_F32, BinaryOp::FloatAdd, false),
    (vop::V_SUB_F32, BinaryOp::FloatSubtract, false),
    (vop::V_SUBREV_F32, BinaryOp::FloatSubtract, true),
    (vop::V_MUL_F32, BinaryOp::FloatMultiply, false),
    (vop::V_MUL_LEGACY_F32, BinaryOp::LegacyMultiply, false),
    (vop::V_MIN_F32, BinaryOp::FloatMinimum, false),
    (vop::V_MAX_F32, BinaryOp::FloatMaximum, false),
    (vop::V_LSHR_B32, BinaryOp::ShiftRightLogical, false),
    (vop::V_LSHRREV_B32, BinaryOp::ShiftRightLogical, true),
    (vop::V_ASHR_I32, BinaryOp::ShiftRightArithmetic, false),
    (vop::V_ASHRREV_I32, BinaryOp::ShiftRightArithmetic, true),
    (vop::V_LSHL_B32, BinaryOp::ShiftLeft, false),
    (vop::V_LSHLREV_B32, BinaryOp::ShiftLeft, true),
    (vop::V_AND_B32, BinaryOp::And, false),
    (vop::V_OR_B32, BinaryOp::Or, false),
    (vop::V_XOR_B32, BinaryOp::Xor, false),
];

pub(super) const UNARY: [(u16, UnaryOp); 21] = [
    (vop::V_CVT_U32_F32, UnaryOp::FloatToUnsigned),
    (vop::V_CVT_I32_F32, UnaryOp::FloatToSigned),
    (vop::V_CVT_F16_F32, UnaryOp::FloatToHalf),
    (vop::V_CVT_F32_F16, UnaryOp::HalfToFloat),
    (vop::V_BFREV_B32, UnaryOp::BitReverse),
    // The flag the `iflag` form would raise for a zero divisor is not observable here.
    (vop::V_RCP_IFLAG_F32, UnaryOp::Reciprocal),
    (vop::V_CVT_F32_I32, UnaryOp::SignedToFloat),
    (vop::V_CVT_F32_U32, UnaryOp::UnsignedToFloat),
    (vop::V_NOT_B32, UnaryOp::Not),
    (vop::V_RCP_F32, UnaryOp::Reciprocal),
    (vop::V_RSQ_F32, UnaryOp::ReciprocalSqrt),
    (vop::V_SQRT_F32, UnaryOp::Sqrt),
    (vop::V_FRACT_F32, UnaryOp::Fract),
    (vop::V_FLOOR_F32, UnaryOp::Floor),
    (vop::V_CEIL_F32, UnaryOp::Ceil),
    (vop::V_TRUNC_F32, UnaryOp::Trunc),
    (vop::V_RNDNE_F32, UnaryOp::RoundEven),
    (vop::V_EXP_F32, UnaryOp::Exp2),
    (vop::V_LOG_F32, UnaryOp::Log2),
    (vop::V_SIN_F32, UnaryOp::SinTurns),
    (vop::V_COS_F32, UnaryOp::CosTurns),
];

/// Where a multiply-add takes its three operands from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Term {
    Source(usize),
    /// The destination register's value before the instruction (`v_mac`).
    Destination,
}

/// `result = a * b + c`, as two separately rounded operations. `true` uses the legacy multiply.
pub(super) const MULTIPLY_ADD: [(u16, [Term; 3], bool); 6] = [
    (
        vop::V_MAD_F32,
        [Term::Source(0), Term::Source(1), Term::Source(2)],
        false,
    ),
    (
        vop::V_MAD_LEGACY_F32,
        [Term::Source(0), Term::Source(1), Term::Source(2)],
        true,
    ),
    (
        vop::V_MAC_F32,
        [Term::Source(0), Term::Source(1), Term::Destination],
        false,
    ),
    (
        vop::V_MAC_LEGACY_F32,
        [Term::Source(0), Term::Source(1), Term::Destination],
        true,
    ),
    // The literal K is decoded into source 2: madmk is S0 * K + S1, madak is S0 * S1 + K.
    (
        vop::V_MADMK_F32,
        [Term::Source(0), Term::Source(2), Term::Source(1)],
        false,
    ),
    (
        vop::V_MADAK_F32,
        [Term::Source(0), Term::Source(1), Term::Source(2)],
        false,
    ),
];

/// VOP3 output modifier values 1, 2 and 3: multiply the result by 2.0, 4.0 or 0.5.
pub(super) const OUTPUT_SCALE: [f32; 3] = [2.0, 4.0, 0.5];

pub(super) fn has_translation(opcode: u16) -> bool {
    opcode == vop::V_MOV_B32
        || opcode == vop::V_READFIRSTLANE_B32
        || opcode == vop::V_READLANE_B32
        || opcode == vop::V_WRITELANE_B32
        || opcode == vop::V_CNDMASK_B32
        || opcode == vop::V_CVT_FLR_I32_F32
        || super::vector_wide::has_translation(opcode)
        || super::compare::decode(opcode).is_some()
        || super::vector_composite::result_is_float(opcode).is_some()
        || super::vector_carry::has_translation(opcode)
        || super::cube::has_translation(opcode)
        || BINARY.iter().any(|row| row.0 == opcode)
        || UNARY.iter().any(|row| row.0 == opcode)
        || MULTIPLY_ADD.iter().any(|row| row.0 == opcode)
}
