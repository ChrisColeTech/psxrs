//! SOP2, SOPK and SOPC: the scalar ALU on wave-uniform words, `SCC` as AMD's Sea Islands ISA
//! defines it per opcode (shadPS4 `frontend/translate/scalar_alu.cpp` agrees). SOPK and the
//! comparisons are in `scalar_k.rs`.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use crate::model::{Class, Error};

impl Emitter<'_> {
    pub(super) fn scalar(&mut self) -> Result<(), Error> {
        let instruction = self.instruction();
        let name = self.name().to_owned();
        if instruction.class == Class::Sopk {
            return self.scalar_k(&name);
        }
        if instruction.class == Class::Sopc {
            let (left, right) = (instruction.sources[0], instruction.sources[1]);
            if name.starts_with("s_bitcmp") {
                return self.bit_compare(&name, left, right);
            }
            let (left, right) = (self.read(left)?, self.read(right)?);
            let result = self.compare_words(&name["s_cmp_".len()..], left, right)?;
            return self.set_scc(result);
        }
        if name.ends_with("_b64") || name.ends_with("_i64") || name.ends_with("_u64") {
            return self.scalar_wide(&name);
        }
        let (left, right) = (
            self.read(instruction.sources[0])?,
            self.read(instruction.sources[1])?,
        );
        let destination = instruction.destination;
        let (result, scc) = match name.as_str() {
            "s_add_u32" | "s_add_i32" | "s_addc_u32" => return self.scalar_add(&name, left, right),
            "s_sub_u32" | "s_sub_i32" | "s_subb_u32" => return self.scalar_sub(&name, left, right),
            "s_min_i32" | "s_min_u32" | "s_max_i32" | "s_max_u32" => {
                let op = match &name[2..5] {
                    "min" if name.ends_with("i32") => Op::SLessThan,
                    "min" => Op::ULessThan,
                    _ if name.ends_with("i32") => Op::SGreaterThan,
                    _ => Op::UGreaterThan,
                };
                let first = self.test(op, left, right)?;
                (self.select(first, left, right)?, Some(first))
            }
            "s_cselect_b32" => {
                let scc = self.load(self.var.scc)?;
                let set = self.nonzero(scc)?;
                (self.select(set, left, right)?, None)
            }
            "s_mul_i32" => (self.uop(Op::IMul, left, right)?, None),
            "s_bfm_b32" => (self.bit_field_mask(left, right)?, None),
            "s_bfe_u32" | "s_bfe_i32" => {
                let signed = name == "s_bfe_i32";
                let value = self.bit_field_extract(left, right, signed)?;
                let nonzero = self.nonzero(value)?;
                (value, Some(nonzero))
            }
            "s_absdiff_i32" => {
                let difference = self.uop(Op::ISub, left, right)?;
                let (ty, zero) = (self.ty.u32, self.u(0));
                let negative = self.test(Op::SLessThan, difference, zero)?;
                let negated = self.op(Op::SNegate, ty, &[difference])?;
                let value = self.select(negative, negated, difference)?;
                (value, Some(self.nonzero(value)?))
            }
            _ => {
                let op = match name.as_str() {
                    "s_and_b32" => Op::BitwiseAnd,
                    "s_or_b32" => Op::BitwiseOr,
                    "s_xor_b32" => Op::BitwiseXor,
                    "s_lshl_b32" => Op::ShiftLeftLogical,
                    "s_lshr_b32" => Op::ShiftRightLogical,
                    "s_ashr_i32" => Op::ShiftRightArithmetic,
                    "s_andn2_b32" | "s_orn2_b32" | "s_nand_b32" | "s_nor_b32" | "s_xnor_b32" => {
                        let value = self.logic_inverted(&name, left, right)?;
                        let nonzero = self.nonzero(value)?;
                        self.write(destination, value)?;
                        return self.set_scc(nonzero);
                    }
                    _ => return Err(self.refusal("has no rule in the wave model")),
                };
                let right = match op {
                    Op::ShiftLeftLogical | Op::ShiftRightLogical | Op::ShiftRightArithmetic => {
                        let mask = self.u(31);
                        self.uop(Op::BitwiseAnd, right, mask)?
                    }
                    _ => right,
                };
                let value = self.uop(op, left, right)?;
                (value, Some(self.nonzero(value)?))
            }
        };
        self.write(destination, result)?;
        match scc {
            Some(scc) => self.set_scc(scc),
            None => Ok(()),
        }
    }

    /// `andn2`, `orn2`, `nand`, `nor`, `xnor` on words.
    pub fn logic_inverted(&mut self, name: &str, left: Word, right: Word) -> Result<Word, Error> {
        let ty = self.ty.u32;
        let inverse = self.op(Op::Not, ty, &[right])?;
        let kind = &name[2..name.len() - 4];
        Ok(match kind {
            "andn2" => self.uop(Op::BitwiseAnd, left, inverse)?,
            "orn2" => self.uop(Op::BitwiseOr, left, inverse)?,
            "nand" | "nor" | "xnor" => {
                let op = match kind {
                    "nand" => Op::BitwiseAnd,
                    "nor" => Op::BitwiseOr,
                    _ => Op::BitwiseXor,
                };
                let value = self.uop(op, left, right)?;
                self.op(Op::Not, ty, &[value])?
            }
            _ => return Err(self.refusal("has no rule in the wave model")),
        })
    }

    /// `((1 << width) - 1) << offset`, both 5-bit fields.
    fn bit_field_mask(&mut self, width: Word, offset: Word) -> Result<Word, Error> {
        let mask = self.u(31);
        let (width, offset) = (
            self.uop(Op::BitwiseAnd, width, mask)?,
            self.uop(Op::BitwiseAnd, offset, mask)?,
        );
        let below = self.mask_below(width)?;
        self.uop(Op::ShiftLeftLogical, below, offset)
    }

    /// `s_bfe_*`: offset in `fields[4:0]`, width in `fields[22:16]`.
    fn bit_field_extract(
        &mut self,
        value: Word,
        fields: Word,
        signed: bool,
    ) -> Result<Word, Error> {
        let (offset_mask, width_mask, sixteen) = (self.u(31), self.u(0x7f), self.u(16));
        let offset = self.uop(Op::BitwiseAnd, fields, offset_mask)?;
        let width = self.uop(Op::ShiftRightLogical, fields, sixteen)?;
        let width = self.uop(Op::BitwiseAnd, width, width_mask)?;
        self.field(value, offset, width, signed)
    }

    /// Bits `[offset, offset + width)` of `value`, sign-extended when `signed`; 0 for width 0.
    pub fn field(
        &mut self,
        value: Word,
        offset: Word,
        width: Word,
        signed: bool,
    ) -> Result<Word, Error> {
        let (zero, thirty_two) = (self.u(0), self.u(32));
        let room = self.uop(Op::ISub, thirty_two, offset)?;
        let fits = self.test(Op::ULessThan, width, room)?;
        let width = self.select(fits, width, room)?;
        let empty = self.test(Op::IEqual, width, zero)?;
        let op = if signed {
            Op::BitFieldSExtract
        } else {
            Op::BitFieldUExtract
        };
        let ty = self.ty.u32;
        let found = self.op(op, ty, &[value, offset, width])?;
        self.select(empty, zero, found)
    }
}
