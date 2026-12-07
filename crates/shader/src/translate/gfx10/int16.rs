//! 16-bit integer operations (rows flagged `G`): the arithmetic, shifts and min/max of
//! `v_add_nc_u16` and its family, and the compares `v_cmp_{lt,eq,le,gt,ne,ge}_{i16,u16}` with
//! their `v_cmpx_*`. A source is one half of its register (`op_sel` outside SDWA; the select
//! of an SDWA source, then its low 16 bits), read as 16 bits, extended by its sign for the
//! signed operations. A result is the low 16 bits of the 32-bit one, in the half `op_sel` names
//! with the other half kept (`halves.rs`), as for the 16-bit floats (`half_ops.rs`).
//!
//! The ISA text defines them as the operations on 16-bit numbers: the adds and the product
//! wrap (`_nc`: no carry, no clamp unless the clamp bit asks, which has no rule here); a
//! shift takes its amount from the low four bits of the first source; the `rev` forms shift
//! the second source by the first.

use super::super::half_parts::bit;
use super::super::halves::{HALF_BITS, HALF_MASK};
use crate::constants::FIELD_MODIFIERS;
use crate::constants::gfx10_opcodes::{OPERATIONS, vop3};
use crate::model::{BinaryOp as Op, Control, Domain, Error, Instruction, Operand, ValueId};
use crate::translate::Translator;

/// `op_sel` bit 3: the destination's high half.
const DESTINATION_HALF: usize = 3;
/// A shift of 16 bits takes four bits of its amount.
const AMOUNT_MASK: u32 = 15;
/// A VOPC number: its group (0x8 signed, 0xa unsigned) and, in bit 4, `v_cmpx_*`.
const COMPARE_EXEC: u16 = 0x10;

/// Whether the row of a `Class::Gfx10` record is a 16-bit integer operation.
pub(super) fn has_rule(instruction: &Instruction) -> bool {
    OPERATIONS
        .get(usize::from(instruction.opcode))
        .is_some_and(|row| row.has('G'))
}

/// An operation that reads its sources by their sign.
fn signed(number: u16) -> bool {
    matches!(
        number,
        vop3::V_ASHRREV_I16
            | vop3::V_MAX_I16
            | vop3::V_MIN_I16
            | vop3::V_ADD_NC_I16
            | vop3::V_SUB_NC_I16
    )
}

impl Translator<'_> {
    /// Source `index` as 16 bits, in a word (extended by its sign when `signed`).
    fn int16_source(
        &mut self,
        instruction: &Instruction,
        index: usize,
        signed: bool,
    ) -> Result<ValueId, Error> {
        let bits = match instruction.control {
            Control::Half(half) => self.source_half(instruction, index, bit(half.halves, index))?,
            _ => {
                let word = self.source(instruction, index, false)?;
                self.with(Op::And, word, HALF_MASK)?
            }
        };
        match signed {
            true => {
                let raised = self.with(Op::ShiftLeft, bits, HALF_BITS)?;
                self.with(Op::ShiftRightArithmetic, raised, HALF_BITS)
            }
            false => Ok(bits),
        }
    }

    pub(super) fn int16_operation(
        &mut self,
        instruction: &Instruction,
        (class, number): (&str, u16),
    ) -> Result<(), Error> {
        if class == "vopc" {
            return self.int16_compare(instruction, number);
        }
        let Control::Half(half) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        if half.clamp || half.output != 0 {
            let reason = "a clamp or an output scale on a 16-bit integer has no rule";
            return Err(self.error(instruction, FIELD_MODIFIERS, reason));
        }
        let by_sign = signed(number);
        let a = self.int16_source(instruction, 0, by_sign)?;
        let b = self.int16_source(instruction, 1, by_sign)?;
        let amount = |this: &mut Self| this.with(Op::And, a, AMOUNT_MASK);
        let value = match number {
            vop3::V_ADD_NC_U16 | vop3::V_ADD_NC_I16 => self.binary(Op::Add, a, b)?,
            vop3::V_SUB_NC_U16 | vop3::V_SUB_NC_I16 => self.binary(Op::Subtract, a, b)?,
            vop3::V_MUL_LO_U16 => self.binary(Op::Multiply, a, b)?,
            vop3::V_LSHRREV_B16 => {
                let amount = amount(self)?;
                self.binary(Op::ShiftRightLogical, b, amount)?
            }
            vop3::V_ASHRREV_I16 => {
                let amount = amount(self)?;
                self.binary(Op::ShiftRightArithmetic, b, amount)?
            }
            vop3::V_LSHLREV_B16 => {
                let amount = amount(self)?;
                self.binary(Op::ShiftLeft, b, amount)?
            }
            vop3::V_MAX_U16 => self.binary(Op::UnsignedMaximum, a, b)?,
            vop3::V_MIN_U16 => self.binary(Op::UnsignedMinimum, a, b)?,
            vop3::V_MAX_I16 => self.binary(Op::SignedMaximum, a, b)?,
            vop3::V_MIN_I16 => self.binary(Op::SignedMinimum, a, b)?,
            _ => return Err(self.untranslated(instruction)),
        };
        let bits = self.with(Op::And, value, HALF_MASK)?;
        let word = self.in_half(instruction, bits, bit(half.halves, DESTINATION_HALF))?;
        self.write(instruction, instruction.destination, word)
    }

    fn int16_compare(&mut self, instruction: &Instruction, number: u16) -> Result<(), Error> {
        let domain = match number >> 4 & !1 {
            0x8 => Domain::Signed,
            0xa => Domain::Unsigned,
            _ => return Err(self.untranslated(instruction)),
        };
        let outcomes = (number & 7) as u8;
        let by_sign = domain == Domain::Signed;
        let a = self.int16_source(instruction, 0, by_sign)?;
        let b = self.int16_source(instruction, 1, by_sign)?;
        let outcome = self.compare_values(domain, outcomes, a, b)?;
        let lane = self.exec(instruction)?;
        let result = self.and(lane, outcome)?;
        let destination = match number & COMPARE_EXEC != 0 {
            true => Operand::ExecLo,
            false => instruction.destination,
        };
        self.write_mask(instruction, destination, result)
    }
}
