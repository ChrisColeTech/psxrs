//! SOPK (a scalar op with a 16-bit immediate) and the comparisons `s_cmp*`/`v_cmp_*` share,
//! as AMD's Sea Islands ISA defines them.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use crate::model::{Control, Error, Operand};

impl Emitter<'_> {
    /// `left op right` for an `s_cmp_*`/`v_cmp_*` suffix such as `lt_i32` or `ne_u32`.
    pub fn compare_words(&mut self, kind: &str, left: Word, right: Word) -> Result<Word, Error> {
        let signed = kind.ends_with("i32");
        let op = match &kind[..2] {
            "eq" => Op::IEqual,
            "lg" | "ne" => Op::INotEqual,
            "gt" if signed => Op::SGreaterThan,
            "gt" => Op::UGreaterThan,
            "ge" if signed => Op::SGreaterThanEqual,
            "ge" => Op::UGreaterThanEqual,
            "lt" if signed => Op::SLessThan,
            "lt" => Op::ULessThan,
            "le" if signed => Op::SLessThanEqual,
            "le" => Op::ULessThanEqual,
            "f_" => return Ok(self.truth(false)),
            "tr" | "t_" => return Ok(self.truth(true)),
            _ => return Err(self.refusal("a comparison with no rule")),
        };
        self.test(op, left, right)
    }

    /// `s_bitcmp0`/`s_bitcmp1`: `SCC` is whether bit `right` of `left` is 0 or 1.
    pub(super) fn bit_compare(
        &mut self,
        name: &str,
        left: Operand,
        right: Operand,
    ) -> Result<(), Error> {
        let wide = name.ends_with("b64");
        let index = self.read(right)?;
        let value = match wide {
            true => {
                let pair = self.read_pair(left)?;
                let shifted = self.shift_pair("s_lshr_b64", pair, index)?;
                shifted.0
            }
            false => {
                let value = self.read(left)?;
                let mask = self.u(31);
                let index = self.uop(Op::BitwiseAnd, index, mask)?;
                self.uop(Op::ShiftRightLogical, value, index)?
            }
        };
        let one = self.u(1);
        let bit = self.uop(Op::BitwiseAnd, value, one)?;
        let set = self.nonzero(bit)?;
        let result = if name.starts_with("s_bitcmp1") {
            set
        } else {
            self.not(set)?
        };
        self.set_scc(result)
    }

    pub(super) fn scalar_k(&mut self, name: &str) -> Result<(), Error> {
        let instruction = self.instruction();
        let Control::Immediate(raw) = instruction.control else {
            return Err(self.refusal("an SOPK without its immediate"));
        };
        let signed = self.u(raw as i16 as i32 as u32);
        let destination = instruction.destination;
        match name {
            "s_movk_i32" => self.write(destination, signed),
            "s_cmovk_i32" => {
                let (scc, old) = (self.load(self.var.scc)?, self.read(destination)?);
                let set = self.nonzero(scc)?;
                let value = self.select(set, signed, old)?;
                self.write(destination, value)
            }
            "s_addk_i32" => {
                let old = self.read(destination)?;
                self.scalar_add("s_add_i32", old, signed)?;
                Ok(())
            }
            "s_mulk_i32" => {
                let old = self.read(destination)?;
                let value = self.uop(Op::IMul, old, signed)?;
                self.write(destination, value)
            }
            _ if name.starts_with("s_cmpk_") => {
                let kind = &name["s_cmpk_".len()..];
                let immediate = match kind.ends_with("u32") {
                    true => self.u(u32::from(raw)),
                    false => signed,
                };
                let left = self.read(destination)?;
                let result = self.compare_words(kind, left, immediate)?;
                self.set_scc(result)
            }
            _ => Err(self.refusal("has no rule in the wave model")),
        }
    }
}
