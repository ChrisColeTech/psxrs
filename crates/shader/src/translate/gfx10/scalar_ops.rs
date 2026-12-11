//! gfx10's SOP2 integer operations beyond gfx7's, each as the ISA text defines it. The other
//! classes are in `scalar_bits`, the parts they share in `scalar_math`.

use super::COMPARE_GREATER;
use crate::constants::gfx10_opcodes::sop2;
use crate::constants::{COMPARE_LESS, FIELD_OPERAND};
use crate::model::{BinaryOp as Op, Domain, Error, Instruction, Operand, ValueId};
use crate::translate::Translator;

const HALF_BITS: u32 = 16;
const LOW_HALF: u32 = 0xffff;
const HIGH_HALF: u32 = 0xffff_0000;
pub(super) const LONG_SHIFT_MASK: u32 = 63;

impl Translator<'_> {
    pub(super) fn two(&mut self, instruction: &Instruction) -> Result<[ValueId; 2], Error> {
        let a = self.read(instruction, instruction.sources[0])?;
        Ok([a, self.read(instruction, instruction.sources[1])?])
    }

    pub(super) fn result(
        &mut self,
        instruction: &Instruction,
        value: ValueId,
    ) -> Result<(), Error> {
        self.write(instruction, instruction.destination, value)
    }

    /// The two words of a 64-bit source: a register pair, or a constant extended as
    /// `s_mov_b64` extends it.
    pub(super) fn pair(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<[ValueId; 2], Error> {
        let high = match operand {
            Operand::Sgpr(low) => Operand::Sgpr(low.saturating_add(1)),
            Operand::VccLo => Operand::VccHi,
            Operand::ExecLo => Operand::ExecHi,
            Operand::Constant(word) => {
                Operand::Constant(if word >> 31 == 0 { 0 } else { u32::MAX })
            }
            _ => {
                let reason = "a 64-bit source other than a register pair has no rule";
                return Err(self.error(instruction, FIELD_OPERAND, reason));
            }
        };
        Ok([
            self.read(instruction, operand)?,
            self.read(instruction, high)?,
        ])
    }

    /// The destination pair of a 64-bit result.
    fn pair_out(&self, instruction: &Instruction) -> Result<[Operand; 2], Error> {
        match instruction.destination {
            Operand::Sgpr(low) => Ok([low, low.saturating_add(1)].map(Operand::Sgpr)),
            Operand::VccLo => Ok([Operand::VccLo, Operand::VccHi]),
            _ => Err(self.untranslated(instruction)),
        }
    }

    pub(super) fn scalar_integer(
        &mut self,
        instruction: &Instruction,
        (class, number): (&str, u16),
    ) -> Result<(), Error> {
        if class != "sop2" {
            return self.scalar_bits(instruction, (class, number));
        }
        match number {
            sop2::S_MIN_I32 | sop2::S_MIN_U32 | sop2::S_MAX_I32 | sop2::S_MAX_U32 => {
                let [a, b] = self.two(instruction)?;
                let (op, domain, outcome) = match number {
                    sop2::S_MIN_I32 => (Op::SignedMinimum, Domain::Signed, COMPARE_LESS),
                    sop2::S_MIN_U32 => (Op::UnsignedMinimum, Domain::Unsigned, COMPARE_LESS),
                    sop2::S_MAX_I32 => (Op::SignedMaximum, Domain::Signed, COMPARE_GREATER),
                    _ => (Op::UnsignedMaximum, Domain::Unsigned, COMPARE_GREATER),
                };
                let value = self.binary(op, a, b)?;
                self.result(instruction, value)?;
                let picked = self.compare_values(domain, outcome, a, b)?;
                self.set_scc(instruction, picked)
            }
            // a - b - SCC, and SCC the borrow.
            sop2::S_SUBB_U32 => {
                let [a, b] = self.two(instruction)?;
                let borrow = self.read(instruction, Operand::Scc)?;
                let first = self.binary(Op::Subtract, a, b)?;
                let value = self.binary(Op::Subtract, first, borrow)?;
                self.result(instruction, value)?;
                let under = self.compare_values(Domain::Unsigned, COMPARE_LESS, a, b)?;
                let again = self.compare_values(Domain::Unsigned, COMPARE_LESS, first, borrow)?;
                let out = self.or(under, again)?;
                self.set_scc(instruction, out)
            }
            sop2::S_ABSDIFF_I32 => {
                let [a, b] = self.two(instruction)?;
                let difference = self.binary(Op::Subtract, a, b)?;
                self.absolute(instruction, difference)
            }
            sop2::S_MUL_HI_I32 => {
                let [a, b] = self.two(instruction)?;
                let value = self.binary(Op::MultiplyHighSigned, a, b)?;
                self.result(instruction, value)
            }
            sop2::S_LSHL1_ADD_U32 => self.shift_add_by(instruction, 1),
            sop2::S_LSHL2_ADD_U32 => self.shift_add_by(instruction, 2),
            sop2::S_LSHL3_ADD_U32 => self.shift_add_by(instruction, 3),
            sop2::S_LSHL4_ADD_U32 => self.shift_add_by(instruction, 4),
            sop2::S_PACK_LL_B32_B16 | sop2::S_PACK_LH_B32_B16 | sop2::S_PACK_HH_B32_B16 => {
                let [a, b] = self.two(instruction)?;
                let low = match number {
                    sop2::S_PACK_HH_B32_B16 => self.with(Op::ShiftRightLogical, a, HALF_BITS)?,
                    _ => self.with(Op::And, a, LOW_HALF)?,
                };
                let high = match number {
                    sop2::S_PACK_LL_B32_B16 => self.with(Op::ShiftLeft, b, HALF_BITS)?,
                    _ => self.with(Op::And, b, HIGH_HALF)?,
                };
                let value = self.binary(Op::Or, low, high)?;
                self.result(instruction, value)
            }
            sop2::S_BFE_I32 => self.signed_field(instruction),
            sop2::S_BFM_B64 => {
                let [width, first] = self.two(instruction)?;
                let ones = self.long_ones(width)?;
                let first = self.with(Op::And, first, LONG_SHIFT_MASK)?;
                let [low, high] = self.long_left(ones, first)?;
                let [out_low, out_high] = self.pair_out(instruction)?;
                self.write(instruction, out_low, low)?;
                self.write(instruction, out_high, high)
            }
            _ => Err(self.untranslated(instruction)),
        }
    }
}
