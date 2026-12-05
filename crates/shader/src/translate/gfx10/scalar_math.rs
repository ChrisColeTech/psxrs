//! Parts the gfx10 scalar integer rules share: absolute values, the lowest set bit, a signed
//! field, and 64-bit masks of ones and shifts.

use super::COMPARE_EQUAL;
use super::scalar_ops::LONG_SHIFT_MASK;
use crate::constants::{COMPARE_LESS, SHIFT_MASK};
use crate::model::{BinaryOp as Op, Domain, Error, Instruction, UnaryOp, ValueId};
use crate::translate::Translator;

const FIELD_WIDTH_SHIFT: u32 = 16;
const FIELD_WIDTH_MASK: u32 = 0x7f;

impl Translator<'_> {
    /// |value| as a signed word (the most negative stays itself), and SCC "not zero".
    pub(super) fn absolute(
        &mut self,
        instruction: &Instruction,
        value: ValueId,
    ) -> Result<(), Error> {
        let negated = self.unary(UnaryOp::Not, value)?;
        let negated = self.with(Op::Add, negated, 1)?;
        let value = self.binary(Op::SignedMaximum, value, negated)?;
        self.result(instruction, value)?;
        self.set_nonzero(instruction, value)
    }

    /// The number of the lowest set bit, or -1 when none is.
    pub(super) fn lowest_set(&mut self, value: ValueId) -> Result<ValueId, Error> {
        let negated = self.unary(UnaryOp::Not, value)?;
        let negated = self.with(Op::Add, negated, 1)?;
        let lowest = self.binary(Op::And, value, negated)?;
        let below = self.with(Op::Subtract, lowest, 1)?;
        let count = self.unary(UnaryOp::BitCount, below)?;
        let zero = self.constant(0)?;
        let none = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, value, zero)?;
        let all = self.constant(u32::MAX)?;
        self.select(none, all, count)
    }

    /// `s_bfe_i32`: the field, extended by its top bit; SCC when it is not zero. A width of 32
    /// or more takes the rest of the word, and a width of 0 gives 0.
    pub(super) fn signed_field(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let [value, field] = self.two(instruction)?;
        let first = self.with(Op::And, field, SHIFT_MASK)?;
        let width = self.with(Op::ShiftRightLogical, field, FIELD_WIDTH_SHIFT)?;
        let width = self.with(Op::And, width, FIELD_WIDTH_MASK)?;
        let moved = self.binary(Op::ShiftRightArithmetic, value, first)?;
        let thirty_two = self.constant(u32::BITS)?;
        let spare = self.binary(Op::Subtract, thirty_two, width)?;
        let raised = self.binary(Op::ShiftLeft, moved, spare)?;
        let narrow = self.binary(Op::ShiftRightArithmetic, raised, spare)?;
        let zero = self.constant(0)?;
        let wide = self.compare_values(Domain::Unsigned, COMPARE_LESS, width, thirty_two)?;
        let empty = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, width, zero)?;
        let value = self.select(wide, narrow, moved)?;
        let value = self.select(empty, zero, value)?;
        self.result(instruction, value)?;
        self.set_nonzero(instruction, value)
    }

    /// `(1 << (width & 63)) - 1` as two words.
    pub(super) fn long_ones(&mut self, width: ValueId) -> Result<[ValueId; 2], Error> {
        let width = self.with(Op::And, width, LONG_SHIFT_MASK)?;
        let zero = self.constant(0)?;
        let all = self.constant(u32::MAX)?;
        let thirty_two = self.constant(u32::BITS)?;
        let low_width = self.binary(Op::UnsignedMinimum, width, thirty_two)?;
        let high_width = self.binary(Op::Subtract, width, low_width)?;
        let mut words = [zero; 2];
        for (word, bits) in words.iter_mut().zip([low_width, high_width]) {
            let one = self.constant(1)?;
            let bit = self.binary(Op::ShiftLeft, one, bits)?;
            let ones = self.binary(Op::Subtract, bit, one)?;
            let whole = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, bits, thirty_two)?;
            *word = self.select(whole, all, ones)?;
        }
        Ok(words)
    }

    /// Two words shifted left by 0 to 63 bits.
    pub(super) fn long_left(
        &mut self,
        [low, high]: [ValueId; 2],
        amount: ValueId,
    ) -> Result<[ValueId; 2], Error> {
        let zero = self.constant(0)?;
        let moved = self.binary(Op::ShiftLeft, low, amount)?;
        let halved = self.with(Op::ShiftRightLogical, low, 1)?;
        let rest = self.with(Op::Xor, amount, SHIFT_MASK)?;
        let carried = self.binary(Op::ShiftRightLogical, halved, rest)?;
        let raised = self.binary(Op::ShiftLeft, high, amount)?;
        let near = self.binary(Op::Or, raised, carried)?;
        let thirty_two = self.constant(u32::BITS)?;
        let in_low = self.compare_values(Domain::Unsigned, COMPARE_LESS, amount, thirty_two)?;
        Ok([
            self.select(in_low, moved, zero)?,
            self.select(in_low, near, moved)?,
        ])
    }
}
