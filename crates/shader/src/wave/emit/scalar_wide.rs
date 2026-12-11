//! The scalar ALU's carries and 64-bit operations: words in pairs, no 64-bit integers.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use super::core::spirv_error;
use crate::model::{Error, Operand};

impl Emitter<'_> {
    /// `(sum, carry)` of two words, the carry 0 or 1.
    pub fn add_carry(&mut self, left: Word, right: Word) -> Result<(Word, Word), Error> {
        self.pair_result(Op::IAddCarry, left, right)
    }

    /// `(difference, borrow)` of two words, the borrow 0 or 1.
    pub fn sub_borrow(&mut self, left: Word, right: Word) -> Result<(Word, Word), Error> {
        self.pair_result(Op::ISubBorrow, left, right)
    }

    fn pair_result(&mut self, op: Op, left: Word, right: Word) -> Result<(Word, Word), Error> {
        let pair = self.b.type_struct([self.ty.u32, self.ty.u32]);
        let both = self.op(op, pair, &[left, right])?;
        let ty = self.ty.u32;
        let first = (self.b.composite_extract(ty, None, both, [0])).map_err(spirv_error)?;
        let second = (self.b.composite_extract(ty, None, both, [1])).map_err(spirv_error)?;
        Ok((first, second))
    }

    /// Whether a signed result overflowed: `(a ^ r) & (b ^ r)` has its sign bit set, with `b`
    /// already the added value (inverted for a subtraction).
    fn overflowed(&mut self, left: Word, right: Word, result: Word) -> Result<Word, Error> {
        let one = self.uop(Op::BitwiseXor, left, result)?;
        let two = self.uop(Op::BitwiseXor, right, result)?;
        let both = self.uop(Op::BitwiseAnd, one, two)?;
        let zero = self.u(0);
        self.test(Op::SLessThan, both, zero)
    }

    pub(super) fn scalar_add(&mut self, name: &str, left: Word, right: Word) -> Result<(), Error> {
        let (sum, carry) = self.add_carry(left, right)?;
        let (sum, scc) = match name {
            "s_add_i32" => (sum, self.overflowed(left, right, sum)?),
            "s_addc_u32" => {
                let scc = self.load(self.var.scc)?;
                let (sum, again) = self.add_carry(sum, scc)?;
                let carry = self.uop(Op::BitwiseOr, carry, again)?;
                (sum, self.nonzero(carry)?)
            }
            _ => (sum, self.nonzero(carry)?),
        };
        self.write(self.instruction().destination, sum)?;
        self.set_scc(scc)
    }

    pub(super) fn scalar_sub(&mut self, name: &str, left: Word, right: Word) -> Result<(), Error> {
        let (difference, borrow) = self.sub_borrow(left, right)?;
        let (difference, scc) = match name {
            "s_sub_i32" => {
                let ty = self.ty.u32;
                let inverted = self.op(Op::Not, ty, &[right])?;
                (difference, self.overflowed(left, inverted, difference)?)
            }
            "s_subb_u32" => {
                let scc = self.load(self.var.scc)?;
                let (difference, again) = self.sub_borrow(difference, scc)?;
                let borrow = self.uop(Op::BitwiseOr, borrow, again)?;
                (difference, self.nonzero(borrow)?)
            }
            _ => (difference, self.nonzero(borrow)?),
        };
        self.write(self.instruction().destination, difference)?;
        self.set_scc(scc)
    }

    /// The 64-bit SOP2 operations.
    pub(super) fn scalar_wide(&mut self, name: &str) -> Result<(), Error> {
        let instruction = self.instruction();
        let destination = instruction.destination;
        let left = self.read_pair(instruction.sources[0])?;
        let shifts = ["s_lshl_b64", "s_lshr_b64", "s_ashr_i64"].contains(&name);
        if shifts {
            let amount = self.read(instruction.sources[1])?;
            let value = self.shift_pair(name, left, amount)?;
            return self.write_pair_scc(destination, value);
        }
        let right = self.read_pair(instruction.sources[1])?;
        let value = match name {
            "s_cselect_b64" => {
                let scc = self.load(self.var.scc)?;
                let set = self.nonzero(scc)?;
                let low = self.select(set, left.0, right.0)?;
                let high = self.select(set, left.1, right.1)?;
                return self.write_pair(destination, (low, high));
            }
            "s_and_b64" | "s_or_b64" | "s_xor_b64" => {
                let op = match name {
                    "s_and_b64" => Op::BitwiseAnd,
                    "s_or_b64" => Op::BitwiseOr,
                    _ => Op::BitwiseXor,
                };
                (
                    self.uop(op, left.0, right.0)?,
                    self.uop(op, left.1, right.1)?,
                )
            }
            _ if ["andn2", "orn2", "nand", "nor", "xnor"]
                .iter()
                .any(|kind| name == format!("s_{kind}_b64")) =>
            {
                (
                    self.logic_inverted(name, left.0, right.0)?,
                    self.logic_inverted(name, left.1, right.1)?,
                )
            }
            _ => return Err(self.refusal("has no rule in the wave model")),
        };
        self.write_pair_scc(destination, value)
    }

    /// Writes a 64-bit result and sets `SCC` to whether it is non-zero.
    pub fn write_pair_scc(
        &mut self,
        destination: Operand,
        value: (Word, Word),
    ) -> Result<(), Error> {
        self.write_pair(destination, value)?;
        let either = self.uop(Op::BitwiseOr, value.0, value.1)?;
        let nonzero = self.nonzero(either)?;
        self.set_scc(nonzero)
    }

    /// A 64-bit shift by `amount & 63`.
    pub fn shift_pair(
        &mut self,
        name: &str,
        (low, high): (Word, Word),
        amount: Word,
    ) -> Result<(Word, Word), Error> {
        let (mask, thirty_two, zero, thirty_one) = (self.u(63), self.u(32), self.u(0), self.u(31));
        let amount = self.uop(Op::BitwiseAnd, amount, mask)?;
        let far = self.test(Op::UGreaterThanEqual, amount, thirty_two)?;
        let none = self.test(Op::IEqual, amount, zero)?;
        let near = self.uop(Op::BitwiseAnd, amount, thirty_one)?;
        let back = self.uop(Op::ISub, thirty_two, near)?;
        let back = self.uop(Op::BitwiseAnd, back, thirty_one)?;
        let (near_low, near_high, far_low, far_high) = if name.contains("lshl") {
            let carried = self.uop(Op::ShiftRightLogical, low, back)?;
            let shifted = self.uop(Op::ShiftLeftLogical, high, near)?;
            let high_near = self.uop(Op::BitwiseOr, shifted, carried)?;
            let low_near = self.uop(Op::ShiftLeftLogical, low, near)?;
            let high_far = self.uop(Op::ShiftLeftLogical, low, near)?;
            (low_near, high_near, zero, high_far)
        } else {
            let op = match name.contains("ashr") {
                true => Op::ShiftRightArithmetic,
                false => Op::ShiftRightLogical,
            };
            let carried = self.uop(Op::ShiftLeftLogical, high, back)?;
            let shifted = self.uop(Op::ShiftRightLogical, low, near)?;
            let low_near = self.uop(Op::BitwiseOr, shifted, carried)?;
            let high_near = self.uop(op, high, near)?;
            let low_far = self.uop(op, high, near)?;
            let fill = match op {
                Op::ShiftRightArithmetic => self.uop(op, high, thirty_one)?,
                _ => zero,
            };
            (low_near, high_near, low_far, fill)
        };
        let low_shifted = self.select(far, far_low, near_low)?;
        let high_shifted = self.select(far, far_high, near_high)?;
        Ok((
            self.select(none, low, low_shifted)?,
            self.select(none, high, high_shifted)?,
        ))
    }
}
