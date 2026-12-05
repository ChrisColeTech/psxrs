//! Scalar operations gfx7 has no rule for: bit fields, and a shift followed by an addition.

use crate::constants::{COMPARE_LESS, COMPARE_NOT_EQUAL, FIELD_OPERAND, SHIFT_MASK};
use crate::model::{BinaryOp as Op, Domain, Error, Instruction, Operand, ValueId};
use crate::translate::Translator;

/// A field's second source: its first bit, then its width from bit 16 on.
const FIELD_WIDTH_SHIFT: u32 = 16;
const FIELD_WIDTH_MASK: u32 = 0x7f;
/// The bits of a 64-bit field's first bit, and the one that says it is in the high word.
const LONG_SHIFT_MASK: u32 = 63;
const LONG_BITS: u32 = 64;
const HIGH_WORD: u32 = 32;

impl Translator<'_> {
    fn below(&mut self, value: ValueId, limit: u32) -> Result<ValueId, Error> {
        let limit = self.constant(limit)?;
        self.compare_values(Domain::Unsigned, COMPARE_LESS, value, limit)
    }

    /// The bits `mask` of `value >> shift`.
    fn masked(&mut self, value: ValueId, shift: u32, mask: u32) -> Result<ValueId, Error> {
        let shifted = match shift {
            0 => value,
            _ => self.with(Op::ShiftRightLogical, value, shift)?,
        };
        self.with(Op::And, shifted, mask)
    }

    /// The lowest `width` bits of a word, and all of them from a width of 32 up.
    fn lowest(&mut self, value: ValueId, width: ValueId) -> Result<ValueId, Error> {
        let one = self.constant(1)?;
        let bit = self.binary(Op::ShiftLeft, one, width)?;
        let mask = self.binary(Op::Subtract, bit, one)?;
        let part = self.binary(Op::And, value, mask)?;
        let narrow = self.below(width, u32::BITS)?;
        self.select(narrow, part, value)
    }

    pub(super) fn set_nonzero(
        &mut self,
        instruction: &Instruction,
        value: ValueId,
    ) -> Result<(), Error> {
        let zero = self.constant(0)?;
        let any = self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, value, zero)?;
        self.set_scc(instruction, any)
    }

    /// `s_bfe_u32`: the bits of the field, and SCC when any is set. A width of 32 or more
    /// takes the rest of the word.
    pub(super) fn scalar_field(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let value = self.read(instruction, instruction.sources[0])?;
        let field = self.read(instruction, instruction.sources[1])?;
        let first = self.masked(field, 0, SHIFT_MASK)?;
        let width = self.masked(field, FIELD_WIDTH_SHIFT, FIELD_WIDTH_MASK)?;
        let shifted = self.binary(Op::ShiftRightLogical, value, first)?;
        let result = self.lowest(shifted, width)?;
        self.write(instruction, instruction.destination, result)?;
        self.set_nonzero(instruction, result)
    }

    /// `s_bfe_u64`: the same for a pair of registers, with six bits for the first bit.
    pub(super) fn scalar_long_field(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Operand::Sgpr(source) = instruction.sources[0] else {
            let reason = "a 64-bit field of something other than a register pair has no rule";
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let destinations = match instruction.destination {
            Operand::Sgpr(low) => [low, low.saturating_add(1)].map(Operand::Sgpr),
            Operand::VccLo => [Operand::VccLo, Operand::VccHi],
            _ => return Err(self.untranslated(instruction)),
        };
        let low = self.read(instruction, Operand::Sgpr(source))?;
        let high = self.read(instruction, Operand::Sgpr(source.saturating_add(1)))?;
        let field = self.read(instruction, instruction.sources[1])?;
        let first = self.masked(field, 0, LONG_SHIFT_MASK)?;
        let width = self.masked(field, FIELD_WIDTH_SHIFT, FIELD_WIDTH_MASK)?;
        // Shifts use five bits. A first bit in the high word has the same five as its
        // distance from that word's start, and leaves nothing above the result's low word.
        let zero = self.constant(0)?;
        let high_shifted = self.binary(Op::ShiftRightLogical, high, first)?;
        let near = self.joined(low, high, first)?;
        let in_low = self.below(first, HIGH_WORD)?;
        let low_part = self.select(in_low, near, high_shifted)?;
        let high_part = self.select(in_low, high_shifted, zero)?;
        // The field's end: below 32 bits it is in the low word, and from 64 up past both.
        let low_result = self.lowest(low_part, width)?;
        let above = self.with(Op::Subtract, width, u32::BITS)?;
        let high_result = self.lowest(high_part, above)?;
        let all = self.below(width, LONG_BITS)?;
        let high_result = self.select(all, high_result, high_part)?;
        let only_low = self.below(width, u32::BITS)?;
        let high_result = self.select(only_low, zero, high_result)?;
        self.write(instruction, destinations[0], low_result)?;
        self.write(instruction, destinations[1], high_result)?;
        let any = self.binary(Op::Or, low_result, high_result)?;
        self.set_nonzero(instruction, any)
    }

    /// `s_lshl_b64`: a register pair shifted left by six bits of the second source, and SCC
    /// when any bit of the result is set.
    pub(super) fn scalar_long_shift(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Operand::Sgpr(source) = instruction.sources[0] else {
            let reason = "a 64-bit shift of something other than a register pair has no rule";
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let destinations = match instruction.destination {
            Operand::Sgpr(low) => [low, low.saturating_add(1)].map(Operand::Sgpr),
            Operand::VccLo => [Operand::VccLo, Operand::VccHi],
            _ => return Err(self.untranslated(instruction)),
        };
        let low = self.read(instruction, Operand::Sgpr(source))?;
        let high = self.read(instruction, Operand::Sgpr(source.saturating_add(1)))?;
        let amount = self.read(instruction, instruction.sources[1])?;
        let amount = self.masked(amount, 0, LONG_SHIFT_MASK)?;
        // Shifts use five bits: below 32 the low word's top bits move into the high word
        // (`low >> 1 >> (31 - n)`, which is 0 for n = 0), from 32 the low word moves up.
        let zero = self.constant(0)?;
        let moved = self.binary(Op::ShiftLeft, low, amount)?;
        let halved = self.with(Op::ShiftRightLogical, low, 1)?;
        let rest = self.with(Op::Xor, amount, SHIFT_MASK)?;
        let carried = self.binary(Op::ShiftRightLogical, halved, rest)?;
        let raised = self.binary(Op::ShiftLeft, high, amount)?;
        let near = self.binary(Op::Or, raised, carried)?;
        let in_low = self.below(amount, HIGH_WORD)?;
        let low_result = self.select(in_low, moved, zero)?;
        let high_result = self.select(in_low, near, moved)?;
        self.write(instruction, destinations[0], low_result)?;
        self.write(instruction, destinations[1], high_result)?;
        let any = self.binary(Op::Or, low_result, high_result)?;
        self.set_nonzero(instruction, any)
    }

    /// The low word of two words shifted right by 0 to 31 bits.
    pub(super) fn joined(
        &mut self,
        low: ValueId,
        high: ValueId,
        shift: ValueId,
    ) -> Result<ValueId, Error> {
        let lower = self.binary(Op::ShiftRightLogical, low, shift)?;
        // `high << (32 - shift)` in two steps, because a shift by 32 would do nothing.
        let left = self.with(Op::Xor, shift, SHIFT_MASK)?;
        let doubled = self.with(Op::ShiftLeft, high, 1)?;
        let upper = self.binary(Op::ShiftLeft, doubled, left)?;
        self.binary(Op::Or, lower, upper)
    }

    /// `s_mul_hi_u32`: the high word of the product. SCC stays as it is.
    pub(super) fn scalar_high_product(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let a = self.read(instruction, instruction.sources[0])?;
        let b = self.read(instruction, instruction.sources[1])?;
        let high = self.binary(Op::MultiplyHighUnsigned, a, b)?;
        self.write(instruction, instruction.destination, high)
    }

    /// `s_lshl1_add_u32` to `s_lshl4_add_u32`: `(a << shift) + b`, and SCC when the exact sum
    /// needs more than 32 bits.
    pub(super) fn shift_add_by(
        &mut self,
        instruction: &Instruction,
        shift: u32,
    ) -> Result<(), Error> {
        let a = self.read(instruction, instruction.sources[0])?;
        let b = self.read(instruction, instruction.sources[1])?;
        let shifted = self.with(Op::ShiftLeft, a, shift)?;
        let sum = self.binary(Op::Add, shifted, b)?;
        self.write(instruction, instruction.destination, sum)?;
        let carried = self.compare_values(Domain::Unsigned, COMPARE_LESS, sum, shifted)?;
        let lost = self.with(Op::ShiftRightLogical, a, u32::BITS - shift)?;
        let zero = self.constant(0)?;
        let lost = self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, lost, zero)?;
        let carry = self.or(carried, lost)?;
        self.set_scc(instruction, carry)
    }
}
