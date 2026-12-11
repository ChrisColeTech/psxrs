//! SOP1 (one-source scalar operations, the `*_saveexec_b64` family among them) and the SOPP
//! instructions that are not segment exits; and the dispatch of an instruction to its
//! family.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use crate::model::{Class, Error};

/// SOPP instructions with nothing to do here: waits for memory (every access completes in
/// order in the module), priority, sleep and cache hints.
const NOTHING: [&str; 6] = [
    "s_nop",
    "s_waitcnt",
    "s_ttracedata",
    "s_sleep",
    "s_setprio",
    "s_icache_inv",
];

impl Emitter<'_> {
    pub(super) fn emit_instruction(&mut self) -> Result<(), Error> {
        match self.instruction().class {
            Class::Sop2 | Class::Sopk | Class::Sopc => self.scalar(),
            Class::Sop1 => self.scalar_one(),
            Class::Sopp if NOTHING.contains(&self.name()) => Ok(()),
            Class::Smrd => self.scalar_memory(),
            Class::Vop => self.vector(),
            Class::Ds => self.lds(),
            Class::Mubuf | Class::Mtbuf => self.buffer(),
            Class::Mimg => self.image(),
            _ => Err(self.refusal("has no rule in the wave model")),
        }
    }

    fn scalar_one(&mut self) -> Result<(), Error> {
        let instruction = self.instruction();
        let name = self.name().to_owned();
        let (destination, source) = (instruction.destination, instruction.sources[0]);
        if name.ends_with("_saveexec_b64") {
            let value = self.read_pair(source)?;
            let exec = (self.load(self.var.exec[0])?, self.load(self.var.exec[1])?);
            let kind = &name[2..name.len() - "_saveexec_b64".len()];
            let mut words = [value.0, value.1];
            for (index, word) in words.iter_mut().enumerate() {
                let old = [exec.0, exec.1][index];
                *word = match kind {
                    "and" => self.uop(Op::BitwiseAnd, *word, old)?,
                    "or" => self.uop(Op::BitwiseOr, *word, old)?,
                    "xor" => self.uop(Op::BitwiseXor, *word, old)?,
                    _ => self.logic_inverted(&format!("s_{kind}_b32"), *word, old)?,
                };
            }
            self.write_pair(destination, exec)?;
            self.store(self.var.exec[0], words[0])?;
            self.store(self.var.exec[1], words[1])?;
            let either = self.uop(Op::BitwiseOr, words[0], words[1])?;
            let nonzero = self.nonzero(either)?;
            return self.set_scc(nonzero);
        }
        if name.ends_with("_b64") && !name.contains("_i32_") {
            return self.scalar_one_wide(&name);
        }
        let value = self.read(source)?;
        let ty = self.ty.u32;
        let (result, scc) = match name.as_str() {
            "s_mov_b32" => (value, false),
            "s_cmov_b32" => {
                let (scc, old) = (self.load(self.var.scc)?, self.read(destination)?);
                let set = self.nonzero(scc)?;
                (self.select(set, value, old)?, false)
            }
            "s_not_b32" => (self.op(Op::Not, ty, &[value])?, true),
            "s_brev_b32" => (self.op(Op::BitReverse, ty, &[value])?, false),
            "s_bcnt1_i32_b32" => (self.op(Op::BitCount, ty, &[value])?, true),
            "s_bcnt0_i32_b32" => {
                let inverse = self.op(Op::Not, ty, &[value])?;
                (self.op(Op::BitCount, ty, &[inverse])?, true)
            }
            "s_ff1_i32_b32" => (self.ext(GLOp::FindILsb, ty, &[value])?, false),
            "s_ff0_i32_b32" => {
                let inverse = self.op(Op::Not, ty, &[value])?;
                (self.ext(GLOp::FindILsb, ty, &[inverse])?, false)
            }
            "s_flbit_i32_b32" | "s_flbit_i32" => {
                let which = match name.as_str() {
                    "s_flbit_i32" => GLOp::FindSMsb,
                    _ => GLOp::FindUMsb,
                };
                (self.counted_from_top(which, value)?, false)
            }
            "s_sext_i32_i8" | "s_sext_i32_i16" => {
                let (zero, width) = (self.u(0), self.u(if name.ends_with("i8") { 8 } else { 16 }));
                (
                    self.op(Op::BitFieldSExtract, ty, &[value, zero, width])?,
                    false,
                )
            }
            "s_abs_i32" => {
                let (zero, negated) = (self.u(0), self.op(Op::SNegate, ty, &[value])?);
                let negative = self.test(Op::SLessThan, value, zero)?;
                (self.select(negative, negated, value)?, true)
            }
            "s_bitset0_b32" | "s_bitset1_b32" => {
                let old = self.read(destination)?;
                (self.set_bit(&name, old, value)?, false)
            }
            "s_wqm_b32" => (self.whole_quads(value)?, true),
            _ => return Err(self.refusal("has no rule in the wave model")),
        };
        self.write(destination, result)?;
        if scc {
            let nonzero = self.nonzero(result)?;
            self.set_scc(nonzero)?;
        }
        Ok(())
    }

    /// `s_flbit_*`: the bit's place counted from the top, -1 when there is none.
    fn counted_from_top(&mut self, which: GLOp, value: Word) -> Result<Word, Error> {
        let ty = self.ty.u32;
        let found = self.ext(which, ty, &[value])?;
        let (none, thirty_one) = (self.u(u32::MAX), self.u(31));
        let missing = self.test(Op::IEqual, found, none)?;
        let counted = self.uop(Op::ISub, thirty_one, found)?;
        self.select(missing, none, counted)
    }

    fn set_bit(&mut self, name: &str, old: Word, index: Word) -> Result<Word, Error> {
        let (mask, one) = (self.u(31), self.u(1));
        let index = self.uop(Op::BitwiseAnd, index, mask)?;
        let bit = self.uop(Op::ShiftLeftLogical, one, index)?;
        if name.starts_with("s_bitset1") {
            return self.uop(Op::BitwiseOr, old, bit);
        }
        let ty = self.ty.u32;
        let clear = self.op(Op::Not, ty, &[bit])?;
        self.uop(Op::BitwiseAnd, old, clear)
    }

    /// Each 4-bit group with any bit set becomes all set.
    fn whole_quads(&mut self, value: Word) -> Result<Word, Error> {
        let (one, two, low) = (self.u(1), self.u(2), self.u(0x1111_1111));
        let shifted = self.uop(Op::ShiftRightLogical, value, one)?;
        let pairs = self.uop(Op::BitwiseOr, value, shifted)?;
        let shifted = self.uop(Op::ShiftRightLogical, pairs, two)?;
        let any = self.uop(Op::BitwiseOr, pairs, shifted)?;
        let any = self.uop(Op::BitwiseAnd, any, low)?;
        let fifteen = self.u(15);
        self.uop(Op::IMul, any, fifteen)
    }

    fn scalar_one_wide(&mut self, name: &str) -> Result<(), Error> {
        let instruction = self.instruction();
        let (destination, source) = (instruction.destination, instruction.sources[0]);
        let value = self.read_pair(source)?;
        let ty = self.ty.u32;
        match name {
            "s_mov_b64" => self.write_pair(destination, value),
            "s_cmov_b64" => {
                let (scc, old) = (self.load(self.var.scc)?, self.read_pair(destination)?);
                let set = self.nonzero(scc)?;
                let low = self.select(set, value.0, old.0)?;
                let high = self.select(set, value.1, old.1)?;
                self.write_pair(destination, (low, high))
            }
            "s_not_b64" => {
                let low = self.op(Op::Not, ty, &[value.0])?;
                let high = self.op(Op::Not, ty, &[value.1])?;
                self.write_pair_scc(destination, (low, high))
            }
            "s_wqm_b64" => {
                let low = self.whole_quads(value.0)?;
                let high = self.whole_quads(value.1)?;
                self.write_pair_scc(destination, (low, high))
            }
            "s_brev_b64" => {
                let low = self.op(Op::BitReverse, ty, &[value.1])?;
                let high = self.op(Op::BitReverse, ty, &[value.0])?;
                self.write_pair(destination, (low, high))
            }
            _ => Err(self.refusal("has no rule in the wave model")),
        }
    }
}
