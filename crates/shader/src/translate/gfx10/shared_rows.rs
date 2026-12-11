//! Which data-share rows have a rule, and what each moves (`shared_ops.rs` translates them).

use crate::constants::gfx10_opcodes::{OPERATIONS, ds};
use crate::model::{Operand, SharedOp};

/// Updates: the operation and whether it returns the word it found.
pub(super) const UPDATES: [(u16, SharedOp, bool); 19] = [
    (ds::DS_ADD_U32, SharedOp::Add, false),
    (ds::DS_SUB_U32, SharedOp::Subtract, false),
    (ds::DS_MIN_I32, SharedOp::SignedMinimum, false),
    (ds::DS_MAX_I32, SharedOp::SignedMaximum, false),
    (ds::DS_MIN_U32, SharedOp::UnsignedMinimum, false),
    (ds::DS_MAX_U32, SharedOp::UnsignedMaximum, false),
    (ds::DS_AND_B32, SharedOp::And, false),
    (ds::DS_OR_B32, SharedOp::Or, false),
    (ds::DS_XOR_B32, SharedOp::Xor, false),
    (ds::DS_ADD_RTN_U32, SharedOp::Add, true),
    (ds::DS_SUB_RTN_U32, SharedOp::Subtract, true),
    (ds::DS_MIN_RTN_I32, SharedOp::SignedMinimum, true),
    (ds::DS_MAX_RTN_I32, SharedOp::SignedMaximum, true),
    (ds::DS_MIN_RTN_U32, SharedOp::UnsignedMinimum, true),
    (ds::DS_MAX_RTN_U32, SharedOp::UnsignedMaximum, true),
    (ds::DS_AND_RTN_B32, SharedOp::And, true),
    (ds::DS_OR_RTN_B32, SharedOp::Or, true),
    (ds::DS_XOR_RTN_B32, SharedOp::Xor, true),
    (ds::DS_WRXCHG_RTN_B32, SharedOp::Exchange, true),
];

/// Two-address forms: the dwords at each address and the unit its offset counts.
pub(super) const PAIRS: [(u16, u8, u32); 8] = [
    (ds::DS_READ2_B32, 1, 4),
    (ds::DS_READ2ST64_B32, 1, 256),
    (ds::DS_READ2_B64, 2, 8),
    (ds::DS_READ2ST64_B64, 2, 512),
    (ds::DS_WRITE2_B32, 1, 4),
    (ds::DS_WRITE2ST64_B32, 1, 256),
    (ds::DS_WRITE2_B64, 2, 8),
    (ds::DS_WRITE2ST64_B64, 2, 512),
];

/// Whole-dword forms with one address, and how many dwords they move.
pub(super) const WHOLE: [(u16, u8); 8] = [
    (ds::DS_READ_B32, 1),
    (ds::DS_READ_B64, 2),
    (ds::DS_READ_B96, 3),
    (ds::DS_READ_B128, 4),
    (ds::DS_WRITE_B32, 1),
    (ds::DS_WRITE_B64, 2),
    (ds::DS_WRITE_B96, 3),
    (ds::DS_WRITE_B128, 4),
];

/// The rows with a rule here.
pub(in crate::translate) fn has_rule(number: u16) -> bool {
    let rows = UPDATES.iter().map(|row| row.0);
    let rows = rows.chain(PAIRS.iter().map(|row| row.0));
    let rows = rows.chain(WHOLE.iter().map(|row| row.0));
    rows.chain([
        ds::DS_READ_ADDTID_B32,
        ds::DS_WRITE_ADDTID_B32,
        ds::DS_CMPST_RTN_B32,
    ])
    .any(|row| row == number)
        || super::shared_narrow::has_rule(number)
}

/// Whether the row writes the data share rather than reading it.
pub(super) fn stores(number: u16) -> bool {
    OPERATIONS
        .iter()
        .find(|row| row.class == "ds" && row.number == number)
        .is_some_and(|row| row.output == 0)
}

/// The register `step` after a register range's first.
pub(super) fn register(operand: Operand, step: u8) -> Operand {
    match operand {
        Operand::Vgpr(first) => Operand::Vgpr(first.wrapping_add(step)),
        other => other,
    }
}
