//! Lane masks from the vector ALU: compares (`v_cmp*`, `v_cmpx*` also into `EXEC`) and the
//! carries of `v_add_i32` and its family. An inactive lane's bit is 0 (Sea Islands ISA,
//! VOPC). A mask a scalar read may see (`facts.rs`) is exchanged: each half's ballot goes to
//! the workgroup's exchange words and the `Pull` segment reads both halves back
//! (`lanes.rs`); any other mask keeps this lane's bit in its own copy, or the half's word in
//! SGPRs the half shares.

use rspirv::spirv::{Op, Scope, Word};

use super::Emitter;
use super::core::spirv_error;
use crate::constants::wave::EXCHANGE_WORDS;
use crate::model::{Error, Operand};

impl Emitter<'_> {
    /// The exchange word `slot` of this wave in this superstep (`previous`: the last one).
    pub fn exchange_word(&mut self, slot: u32, previous: bool) -> Result<Word, Error> {
        let slot = self.u(slot);
        self.exchange_at(slot, previous)
    }

    pub(super) fn exchange_at(&mut self, slot: Word, previous: bool) -> Result<Word, Error> {
        let step = self.load(self.var.step)?;
        let step = match previous {
            true => {
                let one = self.u(1);
                self.uop(Op::ISub, step, one)?
            }
            false => step,
        };
        let one = self.u(1);
        let parity = self.uop(Op::BitwiseAnd, step, one)?;
        let per_parity = self.u(self.entry.waves() * EXCHANGE_WORDS);
        let first = self.uop(Op::IMul, parity, per_parity)?;
        let per_wave = self.u(EXCHANGE_WORDS);
        let wave = self.uop(Op::IMul, self.lane.wave, per_wave)?;
        let at = self.uop(Op::IAdd, first, wave)?;
        let at = self.uop(Op::IAdd, at, slot)?;
        self.shared_word(self.io.exchange, at)
    }

    /// This half's word of the mask whose lane bits are `bit`.
    fn half_ballot(&mut self, bit: Word) -> Result<Word, Error> {
        let (scope, ty) = (self.u(Scope::Subgroup as u32), self.ty.uvec4);
        let ballot = self.b.group_non_uniform_ballot(ty, None, scope, bit);
        let ballot = ballot.map_err(spirv_error)?;
        (self.b.composite_extract(self.ty.u32, None, ballot, [0])).map_err(spirv_error)
    }

    /// Writes the instruction's lane masks from this lane's bit (already 0 when inactive).
    pub fn write_masks(&mut self, bit: Word) -> Result<(), Error> {
        if self.facts.full[self.at] {
            let word = self.half_ballot(bit)?;
            let zero = self.u(0);
            let writer = self.test(Op::IEqual, self.lane.sub, zero)?;
            // Slot 0 holds the low half's word, slot 1 the high half's.
            let (low, high) = (self.u(0), self.u(1));
            let slot = self.select(self.lane.upper, high, low)?;
            let pointer = self.exchange_at(slot, false)?;
            return self.when(writer, |emitter| emitter.store(pointer, word));
        }
        let zero = self.u(0);
        let own = self.select(bit, self.lane.bit, zero)?;
        // SGPRs in workgroup words are one copy the half's lanes share: each stores the
        // half's whole word, not its own bit over the others' (W1c.md §4 W-3).
        let shared = self.io.sgprs.map(|_| self.half_ballot(bit)).transpose()?;
        for first in self.facts.masks[self.at].clone() {
            let operand = mask_operand(first);
            let word = match (operand, shared) {
                (Operand::Sgpr(_), Some(word)) => word,
                _ => own,
            };
            let low = self.select(self.lane.upper, zero, word)?;
            let high = self.select(self.lane.upper, word, zero)?;
            self.write_pair(operand, (low, high))?;
        }
        Ok(())
    }

    pub(super) fn compare(&mut self) -> Result<(), Error> {
        let name = self.name().to_owned();
        let kind = name
            .trim_start_matches("v_cmpsx_")
            .trim_start_matches("v_cmps_")
            .trim_start_matches("v_cmpx_")
            .trim_start_matches("v_cmp_");
        let condition = if kind == "class_f32" {
            self.float_class()?
        } else if let Some(float) = kind.strip_suffix("_f32") {
            let (left, right) = (self.float_source(0)?, self.float_source(1)?);
            self.compare_floats(float, left, right)?
        } else if kind.ends_with("_i32") || kind.ends_with("_u32") {
            let (left, right) = (self.source(0)?, self.source(1)?);
            self.compare_words(kind, left, right)?
        } else {
            return Err(self.refusal("has no rule in the wave model"));
        };
        let active = self.active()?;
        let bit = self.test(Op::LogicalAnd, active, condition)?;
        self.write_masks(bit)
    }

    fn compare_floats(&mut self, kind: &str, left: Word, right: Word) -> Result<Word, Error> {
        let op = match kind {
            "lt" => Op::FOrdLessThan,
            "eq" => Op::FOrdEqual,
            "le" => Op::FOrdLessThanEqual,
            "gt" => Op::FOrdGreaterThan,
            "lg" => Op::FOrdNotEqual,
            "ge" => Op::FOrdGreaterThanEqual,
            "nge" => Op::FUnordLessThan,
            "nlg" => Op::FUnordEqual,
            "ngt" => Op::FUnordLessThanEqual,
            "nle" => Op::FUnordGreaterThan,
            "neq" => Op::FUnordNotEqual,
            "nlt" => Op::FUnordGreaterThanEqual,
            "f" => return Ok(self.truth(false)),
            "tru" => return Ok(self.truth(true)),
            "o" | "u" => {
                let ty = self.ty.bool;
                let one = self.op(Op::IsNan, ty, &[left])?;
                let two = self.op(Op::IsNan, ty, &[right])?;
                let unordered = self.test(Op::LogicalOr, one, two)?;
                return match kind {
                    "u" => Ok(unordered),
                    _ => self.not(unordered),
                };
            }
            _ => return Err(self.refusal("a float comparison with no rule")),
        };
        self.test(op, left, right)
    }

    /// `v_cmp_class_f32`: whether source 0 is in a class source 1's bits name: signalling
    /// NaN, quiet NaN, -inf, -normal, -denormal, -0, +0, +denormal, +normal, +inf.
    fn float_class(&mut self) -> Result<Word, Error> {
        let value = self.float_source(0)?;
        let classes = self.source(1)?;
        let bits = self.word_of(value)?;
        let (sign_mask, exponent_mask, mantissa_mask, quiet) = (
            self.u(0x8000_0000),
            self.u(0x7f80_0000),
            self.u(0x007f_ffff),
            self.u(0x0040_0000),
        );
        let zero = self.u(0);
        let sign = self.uop(Op::BitwiseAnd, bits, sign_mask)?;
        let negative = self.nonzero(sign)?;
        let exponent = self.uop(Op::BitwiseAnd, bits, exponent_mask)?;
        let mantissa = self.uop(Op::BitwiseAnd, bits, mantissa_mask)?;
        let all_ones = self.test(Op::IEqual, exponent, exponent_mask)?;
        let no_exponent = self.test(Op::IEqual, exponent, zero)?;
        let fraction = self.nonzero(mantissa)?;
        let quiet_bit = self.uop(Op::BitwiseAnd, bits, quiet)?;
        let quiet_bit = self.nonzero(quiet_bit)?;
        let nan = self.test(Op::LogicalAnd, all_ones, fraction)?;
        let no_fraction = self.not(fraction)?;
        let infinite = self.test(Op::LogicalAnd, all_ones, no_fraction)?;
        let zero_value = self.test(Op::LogicalAnd, no_exponent, no_fraction)?;
        let denormal = self.test(Op::LogicalAnd, no_exponent, fraction)?;
        let special = self.test(Op::LogicalOr, all_ones, no_exponent)?;
        let normal = self.not(special)?;
        let signalling = self.not(quiet_bit)?;
        let positive = self.not(negative)?;
        let mut found = self.truth(false);
        let parts = [
            (self.test(Op::LogicalAnd, nan, signalling)?, 0),
            (self.test(Op::LogicalAnd, nan, quiet_bit)?, 1),
            (self.test(Op::LogicalAnd, infinite, negative)?, 2),
            (self.test(Op::LogicalAnd, normal, negative)?, 3),
            (self.test(Op::LogicalAnd, denormal, negative)?, 4),
            (self.test(Op::LogicalAnd, zero_value, negative)?, 5),
            (self.test(Op::LogicalAnd, zero_value, positive)?, 6),
            (self.test(Op::LogicalAnd, denormal, positive)?, 7),
            (self.test(Op::LogicalAnd, normal, positive)?, 8),
            (self.test(Op::LogicalAnd, infinite, positive)?, 9),
        ];
        for (is, class) in parts {
            let bit = self.u(1 << class);
            let wanted = self.uop(Op::BitwiseAnd, classes, bit)?;
            let wanted = self.nonzero(wanted)?;
            let both = self.test(Op::LogicalAnd, is, wanted)?;
            found = self.test(Op::LogicalOr, found, both)?;
        }
        Ok(found)
    }
}

/// The operand whose register word is `first`.
pub(super) fn mask_operand(first: u32) -> Operand {
    use crate::constants::wave::{REG_EXEC_HI, REG_EXEC_LO, REG_M0, REG_VCC_HI, REG_VCC_LO};
    match first {
        REG_VCC_LO => Operand::VccLo,
        REG_VCC_HI => Operand::VccHi,
        REG_EXEC_LO => Operand::ExecLo,
        REG_EXEC_HI => Operand::ExecHi,
        REG_M0 => Operand::M0,
        number => Operand::Sgpr(number as u8),
    }
}
