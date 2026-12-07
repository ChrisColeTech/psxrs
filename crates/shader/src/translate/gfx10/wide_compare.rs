//! The 64-bit integer compares, `v_cmp_{lt,eq,le,gt,ne,ge}_{i64,u64}` and their `v_cmpx_*`:
//! two register pairs (or inline integers, sign-extended) compared as 64-bit numbers, the
//! outcome numbered as the 32-bit compares are (bit 0 less, 1 equal, 2 greater; ISA text, and
//! `llvm-mc`'s encodings 0xa0-0xa7, 0xb0-0xb7 signed, 0xe0-0xe7, 0xf0-0xf7 unsigned).
//!
//! In words: the numbers are ordered by their high words (signed for `i64`), then by their low
//! words, unsigned. Less is "high less, or high equal and low less".

use super::super::{COMPARE_EQUAL, COMPARE_GREATER};
use crate::constants::COMPARE_LESS;
use crate::model::{Domain, Error, Instruction, Operand};
use crate::translate::Translator;

/// Whether a VOPC number is one of these.
pub(super) fn has_rule(number: u16) -> bool {
    // Bit 3 set is the 16-bit compares (0xa9-0xae, 0xb9-0xbe).
    matches!(number >> 4, 0xa | 0xb | 0xe | 0xf)
        && number & 8 == 0
        && number & 7 != 0
        && number & 7 != 7
}

impl Translator<'_> {
    pub(in crate::translate::gfx10) fn wide_compare(
        &mut self,
        instruction: &Instruction,
        number: u16,
    ) -> Result<(), Error> {
        let group = number >> 4;
        let domain = if group & 4 == 0 {
            Domain::Signed
        } else {
            Domain::Unsigned
        };
        let exec = group & 1 == 1;
        let outcomes = (number & 7) as u8;
        let [low_a, high_a] = self.source_pair(instruction, 0)?;
        let [low_b, high_b] = self.source_pair(instruction, 1)?;
        let unsigned = Domain::Unsigned;
        let high_less = self.compare_values(domain, COMPARE_LESS, high_a, high_b)?;
        let high_equal = self.compare_values(unsigned, COMPARE_EQUAL, high_a, high_b)?;
        let low_less = self.compare_values(unsigned, COMPARE_LESS, low_a, low_b)?;
        let low_equal = self.compare_values(unsigned, COMPARE_EQUAL, low_a, low_b)?;
        let ties = self.and(high_equal, low_less)?;
        let less = self.or(high_less, ties)?;
        let equal = self.and(high_equal, low_equal)?;
        let mut outcome = self.flag(false)?;
        if outcomes & COMPARE_LESS != 0 {
            outcome = self.or(outcome, less)?;
        }
        if outcomes & COMPARE_EQUAL != 0 {
            outcome = self.or(outcome, equal)?;
        }
        if outcomes & COMPARE_GREATER != 0 {
            let not_greater = self.or(less, equal)?;
            let greater = self.not(not_greater)?;
            outcome = self.or(outcome, greater)?;
        }
        let lane = self.exec(instruction)?;
        let result = self.and(lane, outcome)?;
        let destination = if exec {
            Operand::ExecLo
        } else {
            instruction.destination
        };
        self.write_mask(instruction, destination, result)
    }
}
