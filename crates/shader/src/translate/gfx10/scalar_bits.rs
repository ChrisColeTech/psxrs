//! gfx10's SOP1, SOPC and SOPK integer operations beyond gfx7's, as the ISA text defines them.

use super::COMPARE_EQUAL;
use crate::constants::COMPARE_NOT_EQUAL;
use crate::constants::gfx10_opcodes::{sop1, sopc, sopk};
use crate::model::{BinaryOp as Op, Control, Domain, Error, Instruction, Operand, UnaryOp};
use crate::translate::Translator;

/// `s_cmpk_*`: the outcome mask (bit 0 less, bit 1 equal, bit 2 greater), and how the
/// immediate is extended: by its sign for the signed ones.
const COMPARE_IMMEDIATE: [(u16, Domain, u8); 12] = [
    (sopk::S_CMPK_EQ_I32, Domain::Signed, 0b010),
    (sopk::S_CMPK_LG_I32, Domain::Signed, 0b101),
    (sopk::S_CMPK_GT_I32, Domain::Signed, 0b100),
    (sopk::S_CMPK_GE_I32, Domain::Signed, 0b110),
    (sopk::S_CMPK_LT_I32, Domain::Signed, 0b001),
    (sopk::S_CMPK_LE_I32, Domain::Signed, 0b011),
    (sopk::S_CMPK_EQ_U32, Domain::Unsigned, 0b010),
    (sopk::S_CMPK_LG_U32, Domain::Unsigned, 0b101),
    (sopk::S_CMPK_GT_U32, Domain::Unsigned, 0b100),
    (sopk::S_CMPK_GE_U32, Domain::Unsigned, 0b110),
    (sopk::S_CMPK_LT_U32, Domain::Unsigned, 0b001),
    (sopk::S_CMPK_LE_U32, Domain::Unsigned, 0b011),
];

impl Translator<'_> {
    pub(super) fn scalar_bits(
        &mut self,
        instruction: &Instruction,
        (class, number): (&str, u16),
    ) -> Result<(), Error> {
        let (zero, scc) = (self.constant(0)?, Operand::Scc);
        match (class, number) {
            ("sop1", sop1::S_ABS_I32) => {
                let a = self.read(instruction, instruction.sources[0])?;
                self.absolute(instruction, a)
            }
            ("sop1", sop1::S_BCNT1_I32_B32) => {
                let a = self.read(instruction, instruction.sources[0])?;
                let value = self.unary(UnaryOp::BitCount, a)?;
                self.result(instruction, value)?;
                self.set_nonzero(instruction, value)
            }
            ("sop1", sop1::S_BCNT1_I32_B64) => {
                let [low, high] = self.pair(instruction, instruction.sources[0])?;
                let low = self.unary(UnaryOp::BitCount, low)?;
                let high = self.unary(UnaryOp::BitCount, high)?;
                let value = self.binary(Op::Add, low, high)?;
                self.result(instruction, value)?;
                self.set_nonzero(instruction, value)
            }
            ("sop1", sop1::S_FF1_I32_B32) => {
                let a = self.read(instruction, instruction.sources[0])?;
                let value = self.lowest_set(a)?;
                self.result(instruction, value)
            }
            ("sop1", sop1::S_FF1_I32_B64) => {
                // The low word's lowest bit, else 32 and the high word's, else -1.
                let [low, high] = self.pair(instruction, instruction.sources[0])?;
                let (below, above) = (self.lowest_set(low)?, self.lowest_set(high)?);
                let above = self.with(Op::Add, above, 32)?;
                let none = self.constant(u32::MAX)?;
                let empty = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, high, zero)?;
                let above = self.select(empty, none, above)?;
                let low_empty = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, low, zero)?;
                let value = self.select(low_empty, above, below)?;
                self.result(instruction, value)
            }
            ("sop1", sop1::S_FLBIT_I32_B32) => {
                let a = self.read(instruction, instruction.sources[0])?;
                let reversed = self.unary(UnaryOp::BitReverse, a)?;
                let value = self.lowest_set(reversed)?;
                self.result(instruction, value)
            }
            ("sop1", sop1::S_SEXT_I32_I8 | sop1::S_SEXT_I32_I16) => {
                let a = self.read(instruction, instruction.sources[0])?;
                let spare = if number == sop1::S_SEXT_I32_I8 {
                    24
                } else {
                    16
                };
                let raised = self.with(Op::ShiftLeft, a, spare)?;
                let value = self.with(Op::ShiftRightArithmetic, raised, spare)?;
                self.result(instruction, value)
            }
            ("sop1", sop1::S_BITSET0_B32 | sop1::S_BITSET1_B32) => {
                let a = self.read(instruction, instruction.sources[0])?;
                let old = self.read(instruction, instruction.destination)?;
                let one = self.constant(1)?;
                let bit = self.binary(Op::ShiftLeft, one, a)?;
                let value = match number {
                    sop1::S_BITSET1_B32 => self.binary(Op::Or, old, bit)?,
                    _ => {
                        let others = self.unary(UnaryOp::Not, bit)?;
                        self.binary(Op::And, old, others)?
                    }
                };
                self.result(instruction, value)
            }
            ("sop1", sop1::S_CMOV_B32) => {
                let a = self.read(instruction, instruction.sources[0])?;
                let old = self.read(instruction, instruction.destination)?;
                let condition = self.mask(instruction, scc)?;
                let value = self.select(condition, a, old)?;
                self.result(instruction, value)
            }
            ("sop1", sop1::S_CMOV_B64) => {
                let condition = self.mask(instruction, scc)?;
                let new = self.mask(instruction, instruction.sources[0])?;
                let old = self.mask(instruction, instruction.destination)?;
                let value = self.select(condition, new, old)?;
                self.write_mask(instruction, instruction.destination, value)
            }
            ("sopc", sopc::S_BITCMP0_B32 | sopc::S_BITCMP1_B32) => {
                let [a, b] = self.two(instruction)?;
                let shifted = self.binary(Op::ShiftRightLogical, a, b)?;
                let bit = self.with(Op::And, shifted, 1)?;
                let outcome = match number {
                    sopc::S_BITCMP1_B32 => COMPARE_NOT_EQUAL,
                    _ => COMPARE_EQUAL,
                };
                let holds = self.compare_values(Domain::Unsigned, outcome, bit, zero)?;
                self.set_scc(instruction, holds)
            }
            ("sopc", sopc::S_CMP_EQ_U64 | sopc::S_CMP_LG_U64) => {
                let [a_low, a_high] = self.pair(instruction, instruction.sources[0])?;
                let [b_low, b_high] = self.pair(instruction, instruction.sources[1])?;
                let low = self.binary(Op::Xor, a_low, b_low)?;
                let high = self.binary(Op::Xor, a_high, b_high)?;
                let differ = self.binary(Op::Or, low, high)?;
                let outcome = match number {
                    sopc::S_CMP_EQ_U64 => COMPARE_EQUAL,
                    _ => COMPARE_NOT_EQUAL,
                };
                let holds = self.compare_values(Domain::Unsigned, outcome, differ, zero)?;
                self.set_scc(instruction, holds)
            }
            ("sopk", number) => self.compare_immediate(instruction, number),
            _ => Err(self.untranslated(instruction)),
        }
    }

    /// `s_cmpk_*`: the register against the immediate.
    fn compare_immediate(&mut self, instruction: &Instruction, number: u16) -> Result<(), Error> {
        let row = COMPARE_IMMEDIATE.iter().find(|row| row.0 == number);
        let (Some((_, domain, outcome)), Control::Immediate(immediate)) =
            (row, instruction.control)
        else {
            return Err(self.untranslated(instruction));
        };
        let word = match domain {
            Domain::Signed => i32::from(immediate.cast_signed()).cast_unsigned(),
            _ => u32::from(immediate),
        };
        let a = self.read(instruction, instruction.destination)?;
        let b = self.constant(word)?;
        let holds = self.compare_values(*domain, *outcome, a, b)?;
        self.set_scc(instruction, holds)
    }
}
