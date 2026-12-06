//! SOP1, SOP2, SOPK and SOPC: 32-bit scalar arithmetic with its SCC result. The 64-bit mask
//! operations are in `scalar_masks`.

use super::Translator;
use super::scalar_tables::{COMPARE, Flag, IMMEDIATE, MASK, MASK_MOVE, WORD};
use crate::constants::opcodes::{sop1, sop2};
use crate::constants::{COMPARE_LESS, COMPARE_NOT_EQUAL};
use crate::model::{
    BinaryOp, Class, Control, Domain, Error, Instruction, LogicOp, Operand, UnaryOp, ValueId,
};

impl Translator<'_> {
    pub(super) fn set_scc(
        &mut self,
        instruction: &Instruction,
        value: ValueId,
    ) -> Result<(), Error> {
        self.write(instruction, Operand::Scc, value)
    }

    /// SCC after `result = left op right`.
    fn status(
        &mut self,
        instruction: &Instruction,
        (op, flag): (BinaryOp, Flag),
        [left, right, result]: [ValueId; 3],
    ) -> Result<(), Error> {
        let zero = self.constant(0)?;
        let unsigned = Domain::Unsigned;
        let scc = match flag {
            Flag::Unchanged => return Ok(()),
            Flag::NonZero => self.compare_values(unsigned, COMPARE_NOT_EQUAL, result, zero)?,
            Flag::Carry => self.compare_values(unsigned, COMPARE_LESS, result, left)?,
            Flag::Borrow => self.compare_values(unsigned, COMPARE_LESS, left, right)?,
            Flag::SignedOverflow => {
                // Addition overflows when both operands differ in sign from the result;
                // subtraction when the operands differ in sign and the result left's.
                let first = self.binary(BinaryOp::Xor, left, result)?;
                let other = if op == BinaryOp::Subtract {
                    left
                } else {
                    result
                };
                let second = self.binary(BinaryOp::Xor, right, other)?;
                let both = self.binary(BinaryOp::And, first, second)?;
                self.compare_values(Domain::Signed, COMPARE_LESS, both, zero)?
            }
        };
        self.set_scc(instruction, scc)
    }

    fn scalar_binary(
        &mut self,
        instruction: &Instruction,
        rule: (BinaryOp, Flag),
        sources: [Operand; 2],
    ) -> Result<(), Error> {
        let left = self.read(instruction, sources[0])?;
        let right = self.read(instruction, sources[1])?;
        let result = self.binary(rule.0, left, right)?;
        self.write(instruction, instruction.destination, result)?;
        self.status(instruction, rule, [left, right, result])
    }

    /// `s_addc_u32`: left + right + SCC, and SCC becomes the carry out.
    fn add_with_carry(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let left = self.read(instruction, instruction.sources[0])?;
        let right = self.read(instruction, instruction.sources[1])?;
        let carry_in = self.mask(instruction, Operand::Scc)?;
        let (one, zero) = (self.constant(1)?, self.constant(0)?);
        let carry_word = self.select(carry_in, one, zero)?;
        let sum = self.binary(BinaryOp::Add, left, right)?;
        let result = self.binary(BinaryOp::Add, sum, carry_word)?;
        let first = self.compare_values(Domain::Unsigned, COMPARE_LESS, sum, left)?;
        let second = self.compare_values(Domain::Unsigned, COMPARE_LESS, result, sum)?;
        let carry_out = self.or(first, second)?;
        self.write(instruction, instruction.destination, result)?;
        self.set_scc(instruction, carry_out)
    }

    fn two_source(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let (opcode, sources) = (instruction.opcode, instruction.sources);
        // A wave of 32 uses the 32-bit forms on its masks.
        if self.on_masks(instruction, 2) {
            match opcode {
                sop2::S_AND_B32 => {
                    return self.mask_binary(instruction, LogicOp::And, false, false);
                }
                sop2::S_OR_B32 => return self.mask_binary(instruction, LogicOp::Or, false, false),
                sop2::S_XOR_B32 => {
                    return self.mask_binary(instruction, LogicOp::Xor, false, false);
                }
                sop2::S_CSELECT_B32 => return self.mask_select(instruction),
                _ => {}
            }
        }
        if let Some((_, op, flag)) = WORD.iter().find(|row| row.0 == opcode) {
            return self.scalar_binary(instruction, (*op, *flag), [sources[0], sources[1]]);
        }
        if let Some((_, op, right, result)) = MASK.iter().find(|row| row.0 == opcode) {
            return self.mask_binary(instruction, *op, *right, *result);
        }
        let condition = |this: &mut Self| this.mask(instruction, Operand::Scc);
        match opcode {
            sop2::S_CSELECT_B32 => {
                let condition = condition(self)?;
                let if_true = self.read(instruction, sources[0])?;
                let if_false = self.read(instruction, sources[1])?;
                let value = self.select(condition, if_true, if_false)?;
                self.write(instruction, instruction.destination, value)
            }
            sop2::S_CSELECT_B64 => self.mask_select(instruction),
            // ((1 << S0) - 1) << S1; shifts use the low five bits of their amount.
            sop2::S_BFM_B32 => {
                let one = self.constant(1)?;
                let width = self.read(instruction, sources[0])?;
                let shift = self.read(instruction, sources[1])?;
                let bit = self.binary(BinaryOp::ShiftLeft, one, width)?;
                let ones = self.binary(BinaryOp::Subtract, bit, one)?;
                let value = self.binary(BinaryOp::ShiftLeft, ones, shift)?;
                self.write(instruction, instruction.destination, value)
            }
            sop2::S_ADDC_U32 => self.add_with_carry(instruction),
            _ => Err(self.untranslated(instruction)),
        }
    }

    fn one_source(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let opcode = instruction.opcode;
        if opcode == sop1::S_MOV_B32 && self.on_masks(instruction, 1) {
            let value = self.mask(instruction, instruction.sources[0])?;
            return self.write_mask(instruction, instruction.destination, value);
        }
        if let Some((_, invert)) = MASK_MOVE.iter().find(|row| row.0 == opcode) {
            let mut value = self.mask(instruction, instruction.sources[0])?;
            if opcode == sop1::S_WQM_B64 {
                self.whole_quads(value)?;
            }
            if *invert {
                value = self.not(value)?;
            }
            self.write_mask(instruction, instruction.destination, value)?;
            return self.set_scc(instruction, value);
        }
        match opcode {
            sop1::S_MOV_B32 if self.copied_empty(instruction)? => Ok(()),
            sop1::S_MOV_B32 => {
                let value = self.read(instruction, instruction.sources[0])?;
                self.write(instruction, instruction.destination, value)
            }
            // The source's bits in reverse order; SCC is unchanged.
            sop1::S_BREV_B32 => {
                let value = self.read(instruction, instruction.sources[0])?;
                let value = self.unary(UnaryOp::BitReverse, value)?;
                self.write(instruction, instruction.destination, value)
            }
            sop1::S_MOV_B64 => self.move64(instruction),
            sop1::S_AND_SAVEEXEC_B64 => self.save_exec(instruction),
            sop1::S_SWAPPC_B64 => self.call_fetch(instruction),
            _ => Err(self.untranslated(instruction)),
        }
    }

    /// SOPK: the destination and the sign-extended 16-bit immediate.
    fn immediate(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let (Some((_, rule)), Control::Immediate(immediate)) = (
            IMMEDIATE.iter().find(|row| row.0 == instruction.opcode),
            instruction.control,
        ) else {
            return Err(self.untranslated(instruction));
        };
        let extended = i32::from(immediate.cast_signed()).cast_unsigned();
        let Some(rule) = rule else {
            let value = self.constant(extended)?;
            return self.write(instruction, instruction.destination, value);
        };
        let sources = [instruction.destination, Operand::Constant(extended)];
        self.scalar_binary(instruction, *rule, sources)
    }

    pub(super) fn scalar(&mut self, instruction: &Instruction) -> Result<(), Error> {
        match instruction.class {
            Class::Sop2 => self.two_source(instruction),
            Class::Sop1 => self.one_source(instruction),
            Class::Sopk => self.immediate(instruction),
            _ => {
                let Some((_, domain, mask)) =
                    COMPARE.iter().find(|row| row.0 == instruction.opcode)
                else {
                    return Err(self.untranslated(instruction));
                };
                let left = self.read(instruction, instruction.sources[0])?;
                let right = self.read(instruction, instruction.sources[1])?;
                let outcome = self.compare_values(*domain, *mask, left, right)?;
                self.set_scc(instruction, outcome)
            }
        }
    }
}
