//! SOP2's carry, borrow and min/max forms, which set SCC from their operands.

use super::Translator;
use crate::constants::{COMPARE_EQUAL, COMPARE_LESS};
use crate::model::{BinaryOp, Domain, Error, Instruction, Operand};

impl Translator<'_> {
    /// `s_addc_u32`: left + right + SCC, and SCC becomes the carry out.
    pub(super) fn add_with_carry(&mut self, instruction: &Instruction) -> Result<(), Error> {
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

    /// `s_subb_u32`: left - right - SCC, and SCC becomes the borrow out.
    pub(super) fn subtract_with_borrow(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let left = self.read(instruction, instruction.sources[0])?;
        let right = self.read(instruction, instruction.sources[1])?;
        let borrow_in = self.mask(instruction, Operand::Scc)?;
        let (one, zero) = (self.constant(1)?, self.constant(0)?);
        let borrow_word = self.select(borrow_in, one, zero)?;
        let difference = self.binary(BinaryOp::Subtract, left, right)?;
        let result = self.binary(BinaryOp::Subtract, difference, borrow_word)?;
        let first = self.compare_values(Domain::Unsigned, COMPARE_LESS, right, left)?;
        let second =
            self.compare_values(Domain::Unsigned, COMPARE_LESS, borrow_word, difference)?;
        let borrow_out = self.or(first, second)?;
        self.write(instruction, instruction.destination, result)?;
        self.set_scc(instruction, borrow_out)
    }

    /// `s_min_*`/`s_max_*`: the result, and SCC is whether it is the first source.
    pub(super) fn min_max(&mut self, instruction: &Instruction, op: BinaryOp) -> Result<(), Error> {
        let left = self.read(instruction, instruction.sources[0])?;
        let right = self.read(instruction, instruction.sources[1])?;
        let result = self.binary(op, left, right)?;
        self.write(instruction, instruction.destination, result)?;
        let equal = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, result, left)?;
        self.set_scc(instruction, equal)
    }
}
