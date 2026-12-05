//! The mask operations gfx7 lacks: the `saveexec` and `wrexec` family on EXEC, and the 32-bit
//! logic forms, which a wave of 32 also uses on its masks. On masks each is an operation on the
//! lane's bit, and SCC is that bit, as for the 64-bit forms (`scalar_masks.rs`).

use crate::constants::gfx10_opcodes::{sop1, sop2};
use crate::model::LogicOp::{self, And, Or, Xor};
use crate::model::{BinaryOp, Error, Instruction, Operand, UnaryOp};
use crate::translate::Translator;

/// `new EXEC = (source, inverted when asked) op (EXEC, inverted when asked)`, inverted when
/// asked; then the destination gets the old EXEC (`saveexec`) or the new one (`wrexec`).
#[derive(Clone, Copy)]
pub(super) struct ExecRule {
    op: LogicOp,
    /// Source, EXEC, result.
    inverts: [bool; 3],
    writes_new: bool,
}

const PLAIN: [bool; 3] = [false; 3];
const NOT_EXEC: [bool; 3] = [false, true, false];
const NOT_RESULT: [bool; 3] = [false, false, true];
const NOT_SOURCE: [bool; 3] = [true, false, false];
const SAVE: bool = false;
const WRITE: bool = true;

/// Both widths of every form, as the ISA text defines them. The 64-bit `s_and_saveexec` is
/// gfx7's (`scalar_masks.rs`) and doesn't get here.
#[rustfmt::skip]
const EXEC_RULES: [(u16, u16, LogicOp, [bool; 3], bool); 12] = [
    (sop1::S_AND_SAVEEXEC_B32, sop1::S_AND_SAVEEXEC_B64, And, PLAIN, SAVE),
    (sop1::S_OR_SAVEEXEC_B32, sop1::S_OR_SAVEEXEC_B64, Or, PLAIN, SAVE),
    (sop1::S_XOR_SAVEEXEC_B32, sop1::S_XOR_SAVEEXEC_B64, Xor, PLAIN, SAVE),
    (sop1::S_ANDN2_SAVEEXEC_B32, sop1::S_ANDN2_SAVEEXEC_B64, And, NOT_EXEC, SAVE),
    (sop1::S_ORN2_SAVEEXEC_B32, sop1::S_ORN2_SAVEEXEC_B64, Or, NOT_EXEC, SAVE),
    (sop1::S_NAND_SAVEEXEC_B32, sop1::S_NAND_SAVEEXEC_B64, And, NOT_RESULT, SAVE),
    (sop1::S_NOR_SAVEEXEC_B32, sop1::S_NOR_SAVEEXEC_B64, Or, NOT_RESULT, SAVE),
    (sop1::S_XNOR_SAVEEXEC_B32, sop1::S_XNOR_SAVEEXEC_B64, Xor, NOT_RESULT, SAVE),
    (sop1::S_ANDN1_SAVEEXEC_B32, sop1::S_ANDN1_SAVEEXEC_B64, And, NOT_SOURCE, SAVE),
    (sop1::S_ORN1_SAVEEXEC_B32, sop1::S_ORN1_SAVEEXEC_B64, Or, NOT_SOURCE, SAVE),
    (sop1::S_ANDN1_WREXEC_B32, sop1::S_ANDN1_WREXEC_B64, And, NOT_SOURCE, WRITE),
    (sop1::S_ANDN2_WREXEC_B32, sop1::S_ANDN2_WREXEC_B64, And, NOT_EXEC, WRITE),
];

/// The 32-bit logic forms gfx7 lacks: the operation, whether the second source is inverted
/// first and whether the result is.
const LOGIC: [(u16, LogicOp, bool, bool); 6] = [
    (sop2::S_ANDN2_B32, LogicOp::And, true, false),
    (sop2::S_ORN2_B32, LogicOp::Or, true, false),
    (sop2::S_NAND_B32, LogicOp::And, false, true),
    (sop2::S_NOR_B32, LogicOp::Or, false, true),
    (sop2::S_XNOR_B32, LogicOp::Xor, false, true),
    (sop2::S_XNOR_B64, LogicOp::Xor, false, true),
];

/// The rule of a SOP1 number in the `saveexec` family.
pub(super) fn exec_rule(number: u16) -> Option<ExecRule> {
    let found = EXEC_RULES
        .iter()
        .find(|row| row.0 == number || row.1 == number);
    found.map(|&(_, _, op, inverts, writes_new)| ExecRule {
        op,
        inverts,
        writes_new,
    })
}

/// The logic rule of a SOP2 number gfx7 lacks.
pub(super) fn logic_rule(number: u16) -> Option<(LogicOp, bool, bool)> {
    let found = LOGIC.iter().find(|row| row.0 == number);
    found.map(|row| (row.1, row.2, row.3))
}

impl Translator<'_> {
    pub(super) fn exec_update(
        &mut self,
        instruction: &Instruction,
        rule: ExecRule,
    ) -> Result<(), Error> {
        let mut source = self.mask(instruction, instruction.sources[0])?;
        let from_source = self.take_doubts();
        let old = self.exec(instruction)?;
        let from_exec = self.take_doubts();
        let [invert_source, invert_exec, invert_result] = rule.inverts;
        if invert_source {
            source = self.not(source)?;
        }
        let other = if invert_exec { self.not(old)? } else { old };
        let mut new = match rule.op {
            And => self.and(source, other)?,
            Or => self.or(source, other)?,
            Xor => self.xor(source, other)?,
        };
        if invert_result {
            new = self.not(new)?;
        }
        let both = match rule.op == And && rule.inverts == PLAIN {
            true => self.and_doubts((source, from_source), (old, from_exec.clone())),
            false => [from_source, from_exec.clone()].concat(),
        };
        let saved = if rule.writes_new { new } else { old };
        self.doubts.read = if rule.writes_new {
            both.clone()
        } else {
            from_exec
        };
        self.write_mask(instruction, instruction.destination, saved)?;
        self.doubts.read = both;
        self.write_mask(instruction, Operand::ExecLo, new)?;
        self.set_scc(instruction, new)
    }

    /// A 32-bit logic form: on masks in a wave of 32 that applies it to one, otherwise on
    /// words with SCC "the result is not zero". The 64-bit `s_xnor_b64` is on masks only.
    pub(super) fn logic32(
        &mut self,
        instruction: &Instruction,
        (op, invert_right, invert_result): (LogicOp, bool, bool),
        wide: bool,
    ) -> Result<(), Error> {
        if wide || self.on_masks(instruction, 2) {
            return self.mask_binary(instruction, op, invert_right, invert_result);
        }
        let left = self.read(instruction, instruction.sources[0])?;
        let mut right = self.read(instruction, instruction.sources[1])?;
        if invert_right {
            right = self.unary(UnaryOp::Not, right)?;
        }
        let op = match op {
            LogicOp::And => BinaryOp::And,
            LogicOp::Or => BinaryOp::Or,
            LogicOp::Xor => BinaryOp::Xor,
        };
        let mut result = self.binary(op, left, right)?;
        if invert_result {
            result = self.unary(UnaryOp::Not, result)?;
        }
        self.write(instruction, instruction.destination, result)?;
        self.set_nonzero(instruction, result)
    }

    /// `s_not_b32`: a mask's bit inverted in a wave of 32, otherwise the word's bits.
    pub(super) fn not32(&mut self, instruction: &Instruction) -> Result<(), Error> {
        if self.on_masks(instruction, 1) {
            let value = self.mask(instruction, instruction.sources[0])?;
            let value = self.not(value)?;
            self.write_mask(instruction, instruction.destination, value)?;
            return self.set_scc(instruction, value);
        }
        let value = self.read(instruction, instruction.sources[0])?;
        let value = self.unary(UnaryOp::Not, value)?;
        self.write(instruction, instruction.destination, value)?;
        self.set_nonzero(instruction, value)
    }
}
