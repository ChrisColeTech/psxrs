//! 16-bit float operations (rows flagged `f` or `F`). A source is one half of its register
//! (`op_sel` picks which outside SDWA), its modifiers act on that 16-bit float, and it is
//! widened to 32 bits, which is exact. A 16-bit result is rounded once (`half_round.rs`) and
//! goes to the half `op_sel` names, the other half kept (`halves.rs`); in SDWA form it is the
//! 16 bits extended with zeros, which SDWA then places (rps5e `write_vgpr_half`).

#[path = "int16.rs"]
mod int16;

use super::half_parts::{Modifiers, bit, modifiers};
use super::halves::HALF_BITS;
use crate::constants::gfx10_opcodes::{OPERATIONS, vop1, vop2, vop3};
use crate::model::{BinaryOp as Op, Error, Instruction, UnaryOp, ValueId};
use crate::translate::Translator;

/// `op_sel` bit 3: the destination's high half.
const DESTINATION_HALF: usize = 3;

/// Whether the row of a `Class::Gfx10` record has this rule.
pub(super) fn has_rule(instruction: &Instruction) -> bool {
    OPERATIONS
        .get(usize::from(instruction.opcode))
        .is_some_and(|row| row.has('f') || row.has('F') || row.has('G'))
}

/// The one-source operations AMD does not define exactly, as their 32-bit forms run.
fn unary(number: u16) -> Option<UnaryOp> {
    Some(match number {
        vop1::V_RCP_F16 => UnaryOp::Reciprocal,
        vop1::V_SQRT_F16 => UnaryOp::Sqrt,
        vop1::V_RSQ_F16 => UnaryOp::ReciprocalSqrt,
        vop1::V_LOG_F16 => UnaryOp::Log2,
        vop1::V_EXP_F16 => UnaryOp::Exp2,
        vop1::V_SIN_F16 => UnaryOp::SinTurns,
        vop1::V_COS_F16 => UnaryOp::CosTurns,
        _ => return None,
    })
}

fn binary(number: u16) -> Option<(Op, bool)> {
    Some(match number {
        vop2::V_ADD_F16 => (Op::FloatAdd, false),
        vop2::V_SUB_F16 => (Op::FloatSubtract, false),
        vop2::V_SUBREV_F16 => (Op::FloatSubtract, true),
        vop2::V_MUL_F16 => (Op::FloatMultiply, false),
        vop2::V_MAX_F16 => (Op::FloatMaximum, false),
        vop2::V_MIN_F16 => (Op::FloatMinimum, false),
        _ => return None,
    })
}

impl Translator<'_> {
    pub(super) fn half_operation(
        &mut self,
        instruction: &Instruction,
        (class, number): (&str, u16),
    ) -> Result<(), Error> {
        if int16::has_rule(instruction) {
            return self.int16_operation(instruction, (class, number));
        }
        let Some(mods) = modifiers(instruction.control) else {
            return Err(self.untranslated(instruction));
        };
        let half = |this: &mut Self, index| this.half_source(instruction, mods, index);
        let float = |this: &mut Self, index| {
            let bits = half(this, index)?;
            this.unary(UnaryOp::HalfToFloat, bits)
        };
        let (value, lost) = match (class, number) {
            ("vopc", _) => return self.half_compare(instruction, number, mods),
            ("vop1", vop1::V_CVT_F32_F16) => {
                let value = float(self, 0)?;
                let value = self.half_result_modifiers(instruction, mods, value, false)?;
                return self.write(instruction, instruction.destination, value);
            }
            ("vop3", vop3::V_PACK_B32_F16) => {
                let (low, high) = (half(self, 0)?, half(self, 1)?);
                let high = self.with(Op::ShiftLeft, high, HALF_BITS)?;
                let value = self.binary(Op::Or, low, high)?;
                return self.write(instruction, instruction.destination, value);
            }
            ("vop1", vop1::V_CVT_F16_F32) => (self.float_source(instruction, mods, 0)?, None),
            ("vop1", number) if let Some(op) = unary(number) => {
                let x = float(self, 0)?;
                match op {
                    UnaryOp::SinTurns | UnaryOp::CosTurns => (self.turns(op, x)?, None),
                    _ => (self.unary(op, x)?, None),
                }
            }
            ("vop2", number) if let Some((op, reversed)) = binary(number) => {
                let (a, b) = (float(self, 0)?, float(self, 1)?);
                let (left, right) = if reversed { (b, a) } else { (a, b) };
                (self.binary(op, left, right)?, None)
            }
            ("vop3", vop3::V_FMA_F16 | vop3::V_MIN3_F16 | vop3::V_MAX3_F16 | vop3::V_MED3_F16) => {
                let operands = [float(self, 0)?, float(self, 1)?, float(self, 2)?];
                let [a, b, c] = operands;
                let op = match number {
                    vop3::V_FMA_F16 => {
                        let (sum, lost) = self.fused_with_loss(operands)?;
                        return self.place_half(instruction, mods, sum, Some(lost));
                    }
                    vop3::V_MED3_F16 => {
                        let median = self.median(operands)?;
                        return self.place_half(instruction, mods, median, None);
                    }
                    vop3::V_MIN3_F16 => Op::FloatMinimum,
                    _ => Op::FloatMaximum,
                };
                let partial = self.binary(op, a, b)?;
                (self.binary(op, partial, c)?, None)
            }
            _ => return Err(self.untranslated(instruction)),
        };
        self.place_half(instruction, mods, value, lost)
    }

    /// A 16-bit result: modified, rounded once, and written to its half.
    fn place_half(
        &mut self,
        instruction: &Instruction,
        mods: Modifiers,
        value: ValueId,
        lost: Option<ValueId>,
    ) -> Result<(), Error> {
        let value = self.half_result_modifiers(instruction, mods, value, true)?;
        let bits = self.half_nearest(value, lost)?;
        let word = match mods.keeps_other_half {
            true => self.in_half(instruction, bits, bit(mods.halves, DESTINATION_HALF))?,
            false => bits,
        };
        self.write(instruction, instruction.destination, word)
    }
}
