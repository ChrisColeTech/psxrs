//! The 64-bit shifts: `v_lshlrev_b64`, `v_lshrrev_b64` and `v_ashrrev_i64` shift the second
//! source, a register pair (or an inline integer, sign-extended), by the low six bits of the
//! first, into a pair (ISA text: `D.u64 = S1.u64 << S0.u[5:0]`, and so on). GTA VI's pixel
//! programs make 64-bit masks so (`s_bfm_b64 vcc, 63, 0`, `v_lshrrev_b64 v[n:n+1], v, vcc`).
//!
//! In words of 32 bits, `n` the amount and `m` its low five bits: below 32 a word takes the
//! bits the other loses (`(high << 1) << (31 - m)` is `high << (32 - m)`, and 0 for `m` 0,
//! which no 32-bit shift gives); from 32 on, one word is the other shifted by `m`, and the
//! other 0 (or the sign).

#[path = "ldexp.rs"]
mod ldexp;
#[path = "wide_compare.rs"]
mod wide_compare;

use crate::constants::FIELD_OPERAND;
use crate::constants::gfx10_opcodes::{vop1, vop3};
use crate::model::{BinaryOp as Op, Domain, Error, Instruction, Operand};
use crate::translate::Translator;

const WORD_BITS_LESS_ONE: u32 = 31;
const AMOUNT_BITS: u32 = 63;
/// A compare's outcome mask for "greater".
const GREATER: u8 = 0b100;

impl Translator<'_> {
    /// The operations of this family that `mod.rs` has no row for: the 64-bit compares.
    pub(in crate::translate) fn more_operation(
        &mut self,
        instruction: &Instruction,
        (class, number): (&str, u16),
    ) -> Result<(), Error> {
        match (class, number) {
            ("vopc", number) if wide_compare::has_rule(number) => {
                self.wide_compare(instruction, number)
            }
            ("vop3", vop3::V_LDEXP_F32) => self.ldexp(instruction),
            ("vop1", vop1::V_CVT_RPI_I32_F32) => self.round_to_signed(instruction),
            _ => Err(self.untranslated(instruction)),
        }
    }

    pub(super) fn wide_shift(
        &mut self,
        instruction: &Instruction,
        number: u16,
    ) -> Result<(), Error> {
        let Operand::Vgpr(low_destination) = instruction.destination else {
            let reason = format!("{:?} as a 64-bit destination", instruction.destination);
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let amount = self.source(instruction, 0, false)?;
        let [low, high] = self.source_pair(instruction, 1)?;
        let amount = self.with(Op::And, amount, AMOUNT_BITS)?;
        let m = self.with(Op::And, amount, WORD_BITS_LESS_ONE)?;
        let limit = self.constant(WORD_BITS_LESS_ONE)?;
        let wide = self.compare_values(Domain::Unsigned, GREATER, amount, limit)?;
        let rest = self.binary(Op::Subtract, limit, m)?;
        let one = self.constant(1)?;
        let zero = self.constant(0)?;
        // (word moved by m, bits the other word gets from it below 32, the far word at 32 on)
        let (near, far) = match number {
            vop3::V_LSHLREV_B64 => (low, high),
            _ => (high, low),
        };
        let (into, across, back) = match number {
            vop3::V_LSHLREV_B64 => (Op::ShiftLeft, Op::ShiftRightLogical, Op::ShiftLeft),
            vop3::V_ASHRREV_I64 => (
                Op::ShiftRightArithmetic,
                Op::ShiftLeft,
                Op::ShiftRightLogical,
            ),
            _ => (Op::ShiftRightLogical, Op::ShiftLeft, Op::ShiftRightLogical),
        };
        // The word the shift moves toward: near (its own bits) below 32, far's from 32 on.
        let moved = self.binary(into, near, m)?;
        let carried = self.binary(across, near, one)?;
        let carried = self.binary(across, carried, rest)?;
        let kept = self.binary(back, far, m)?;
        let toward_small = self.binary(Op::Or, kept, carried)?;
        let emptied = match number {
            vop3::V_ASHRREV_I64 => self.with(Op::ShiftRightArithmetic, near, WORD_BITS_LESS_ONE)?,
            _ => zero,
        };
        let toward = self.select(wide, moved, toward_small)?;
        let from = self.select(wide, emptied, moved)?;
        let (low_value, high_value) = match number {
            vop3::V_LSHLREV_B64 => (from, toward),
            _ => (toward, from),
        };
        let low_value = self.modified(instruction, false, low_value)?;
        self.write(instruction, Operand::Vgpr(low_destination), low_value)?;
        let high_destination = Operand::Vgpr(low_destination.wrapping_add(1));
        self.write(instruction, high_destination, high_value)
    }
}
