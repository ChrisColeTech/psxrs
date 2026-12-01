use super::Translator;
use crate::constants::opcodes::vop;
use crate::constants::{FIELD_MODIFIERS, SIGN_BIT};
use crate::model::{BinaryOp, Control, Error, Instruction, UnaryOp, ValueId, ValueKind};

/// Two-source opcodes that are one IR operation. `true` marks the reversed forms, which take
/// their operands as (source 1, source 0).
const BINARY: [(u16, BinaryOp, bool); 13] = [
    (vop::V_ADD_F32, BinaryOp::FloatAdd, false),
    (vop::V_SUB_F32, BinaryOp::FloatSubtract, false),
    (vop::V_SUBREV_F32, BinaryOp::FloatSubtract, true),
    (vop::V_MUL_F32, BinaryOp::FloatMultiply, false),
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

const UNARY: [(u16, UnaryOp); 3] = [
    (vop::V_CVT_F32_I32, UnaryOp::SignedToFloat),
    (vop::V_CVT_F32_U32, UnaryOp::UnsignedToFloat),
    (vop::V_NOT_B32, UnaryOp::Not),
];

impl Translator<'_> {
    pub(super) fn binary(
        &mut self,
        op: BinaryOp,
        left: ValueId,
        right: ValueId,
    ) -> Result<ValueId, Error> {
        self.word(ValueKind::Binary { op, left, right })
    }

    /// Reads source `index`, applying the VOP3 absolute-value and negate bits when `float`.
    fn source(
        &mut self,
        instruction: &Instruction,
        index: usize,
        float: bool,
    ) -> Result<ValueId, Error> {
        let mut value = self.read(instruction, instruction.sources[index])?;
        let Control::Modifiers {
            absolute, negate, ..
        } = instruction.control
        else {
            return Ok(value);
        };
        let (absolute, negate) = (absolute & (1 << index) != 0, negate & (1 << index) != 0);
        if !float && (absolute || negate) {
            let reason = "source modifiers on an integer operation";
            return Err(self.error(instruction, FIELD_MODIFIERS, reason));
        }
        if absolute {
            let mask = self.constant(!SIGN_BIT)?;
            value = self.binary(BinaryOp::And, value, mask)?;
        }
        if negate {
            let sign = self.constant(SIGN_BIT)?;
            value = self.binary(BinaryOp::Xor, value, sign)?;
        }
        Ok(value)
    }

    pub(super) fn vector(&mut self, instruction: &Instruction) -> Result<(), Error> {
        if let Control::Modifiers { clamp, output, .. } = instruction.control
            && (clamp || output != 0)
        {
            let reason = "clamp and output modifiers are not translated";
            return Err(self.error(instruction, FIELD_MODIFIERS, reason));
        }
        let opcode = instruction.opcode;
        let result = if let Some((_, op, reversed)) = BINARY.iter().find(|row| row.0 == opcode) {
            let first = self.source(instruction, 0, op.is_float())?;
            let second = self.source(instruction, 1, op.is_float())?;
            let (left, right) = if *reversed {
                (second, first)
            } else {
                (first, second)
            };
            self.binary(*op, left, right)?
        } else if let Some((_, op)) = UNARY.iter().find(|row| row.0 == opcode) {
            let value = self.source(instruction, 0, false)?;
            self.word(ValueKind::Unary { op: *op, value })?
        } else if opcode == vop::V_MOV_B32 {
            self.source(instruction, 0, false)?
        } else if opcode == vop::V_MAD_F32 {
            // Multiply, round, then add: the hardware does not fuse this one.
            let first = self.source(instruction, 0, true)?;
            let second = self.source(instruction, 1, true)?;
            let third = self.source(instruction, 2, true)?;
            let product = self.binary(BinaryOp::FloatMultiply, first, second)?;
            self.binary(BinaryOp::FloatAdd, product, third)?
        } else {
            return Err(self.untranslated(instruction));
        };
        self.write(instruction, instruction.destination, result)
    }
}
