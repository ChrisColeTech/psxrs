//! Scalar opcodes that map onto IR operations.

use crate::constants::opcodes::{sop1, sop2, sopc, sopk};
use crate::model::{BinaryOp, Domain, LogicOp};

/// How an instruction sets SCC.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Flag {
    Unchanged,
    /// The result is not zero.
    NonZero,
    /// The unsigned addition carried out of bit 31.
    Carry,
    /// The unsigned subtraction borrowed.
    Borrow,
    /// The signed addition or subtraction overflowed.
    SignedOverflow,
}

/// Two-source 32-bit opcodes.
pub(super) const WORD: [(u16, BinaryOp, Flag); 11] = [
    (sop2::S_ADD_U32, BinaryOp::Add, Flag::Carry),
    (sop2::S_SUB_U32, BinaryOp::Subtract, Flag::Borrow),
    (sop2::S_ADD_I32, BinaryOp::Add, Flag::SignedOverflow),
    (sop2::S_SUB_I32, BinaryOp::Subtract, Flag::SignedOverflow),
    (sop2::S_AND_B32, BinaryOp::And, Flag::NonZero),
    (sop2::S_OR_B32, BinaryOp::Or, Flag::NonZero),
    (sop2::S_XOR_B32, BinaryOp::Xor, Flag::NonZero),
    (sop2::S_LSHL_B32, BinaryOp::ShiftLeft, Flag::NonZero),
    (sop2::S_LSHR_B32, BinaryOp::ShiftRightLogical, Flag::NonZero),
    (
        sop2::S_ASHR_I32,
        BinaryOp::ShiftRightArithmetic,
        Flag::NonZero,
    ),
    (sop2::S_MUL_I32, BinaryOp::Multiply, Flag::Unchanged),
];

/// Two-source mask opcodes: the operation, whether the second source is inverted first, and
/// whether the result is inverted. All set SCC to "the result is not zero".
pub(super) const MASK: [(u16, LogicOp, bool, bool); 7] = [
    (sop2::S_AND_B64, LogicOp::And, false, false),
    (sop2::S_OR_B64, LogicOp::Or, false, false),
    (sop2::S_XOR_B64, LogicOp::Xor, false, false),
    (sop2::S_ANDN2_B64, LogicOp::And, true, false),
    (sop2::S_ORN2_B64, LogicOp::Or, true, false),
    (sop2::S_NAND_B64, LogicOp::And, false, true),
    (sop2::S_NOR_B64, LogicOp::Or, false, true),
];

/// One-source mask opcodes: the destination gets the source (inverted when `true`), and SCC
/// its lane bit. `s_wqm_b64` turns on the other lanes of a quad that has any lane on, which
/// leaves a lane that is on unchanged.
pub(super) const MASK_MOVE: [(u16, bool); 2] = [(sop1::S_NOT_B64, true), (sop1::S_WQM_B64, false)];

/// `s_cmp_*`: the domain and the outcome mask (bit 0 less, bit 1 equal, bit 2 greater).
pub(super) const COMPARE: [(u16, Domain, u8); 12] = [
    (sopc::S_CMP_EQ_I32, Domain::Signed, 0b010),
    (sopc::S_CMP_LG_I32, Domain::Signed, 0b101),
    (sopc::S_CMP_GT_I32, Domain::Signed, 0b100),
    (sopc::S_CMP_GE_I32, Domain::Signed, 0b110),
    (sopc::S_CMP_LT_I32, Domain::Signed, 0b001),
    (sopc::S_CMP_LE_I32, Domain::Signed, 0b011),
    (sopc::S_CMP_EQ_U32, Domain::Unsigned, 0b010),
    (sopc::S_CMP_LG_U32, Domain::Unsigned, 0b101),
    (sopc::S_CMP_GT_U32, Domain::Unsigned, 0b100),
    (sopc::S_CMP_GE_U32, Domain::Unsigned, 0b110),
    (sopc::S_CMP_LT_U32, Domain::Unsigned, 0b001),
    (sopc::S_CMP_LE_U32, Domain::Unsigned, 0b011),
];

/// SOPK opcodes that combine the destination with the sign-extended immediate; `None` is the
/// plain move.
pub(super) const IMMEDIATE: [(u16, Option<(BinaryOp, Flag)>); 3] = [
    (sopk::S_MOVK_I32, None),
    (
        sopk::S_ADDK_I32,
        Some((BinaryOp::Add, Flag::SignedOverflow)),
    ),
    (
        sopk::S_MULK_I32,
        Some((BinaryOp::Multiply, Flag::Unchanged)),
    ),
];

pub(super) fn has_translation(class: crate::model::Class, opcode: u16) -> bool {
    use crate::model::Class;
    match class {
        Class::Sop2 => {
            WORD.iter().any(|row| row.0 == opcode)
                || MASK.iter().any(|row| row.0 == opcode)
                || [
                    sop2::S_CSELECT_B32,
                    sop2::S_CSELECT_B64,
                    sop2::S_BFM_B32,
                    sop2::S_ADDC_U32,
                    sop2::S_SUBB_U32,
                    sop2::S_MIN_I32,
                    sop2::S_MAX_I32,
                    sop2::S_MIN_U32,
                    sop2::S_MAX_U32,
                ]
                .contains(&opcode)
        }
        Class::Sop1 => {
            MASK_MOVE.iter().any(|row| row.0 == opcode)
                || [
                    sop1::S_MOV_B32,
                    sop1::S_BREV_B32,
                    sop1::S_MOV_B64,
                    sop1::S_AND_SAVEEXEC_B64,
                    sop1::S_SWAPPC_B64,
                ]
                .contains(&opcode)
        }
        Class::Sopc => COMPARE.iter().any(|row| row.0 == opcode),
        Class::Sopk => IMMEDIATE.iter().any(|row| row.0 == opcode),
        _ => false,
    }
}
