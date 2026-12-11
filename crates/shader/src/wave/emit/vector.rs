//! VOP1, VOP2 and VOP3: the vector ALU, one lane per invocation. The result is kept only in
//! an active lane; a source SGPR is the wave's word. Integer operations here, floats in
//! `vector_float.rs`, conversions and bit operations in `vector_more.rs`, compares and
//! carries (lane masks) in `compare.rs`, the lane reads in `lanes.rs`.

use super::Emitter;
use crate::model::{Control, Error};
use crate::wave::facts_uses::{CARRY_OUT, is_compare};
use rspirv::spirv::{GLOp, Op, Word};

impl Emitter<'_> {
    /// Source `index`'s word.
    pub fn source(&mut self, index: usize) -> Result<Word, Error> {
        let operand = self.instruction().sources[index];
        self.read(operand)
    }
    /// Writes the destination VGPR in active lanes.
    pub fn result(&mut self, value: Word) -> Result<(), Error> {
        let active = self.active()?;
        let destination = self.instruction().destination;
        self.write_lane(destination, value, active)
    }

    pub(super) fn vector(&mut self) -> Result<(), Error> {
        let name = self.name().to_owned();
        if is_compare(&self.instruction()) {
            return self.compare();
        }
        if CARRY_OUT.contains(&name.as_str()) {
            return self.vector_carry(&name);
        }
        match name.as_str() {
            "v_nop" => return Ok(()),
            "v_readfirstlane_b32" | "v_readlane_b32" => return self.lane_read(),
            "v_writelane_b32" => return self.lane_write(),
            "v_mbcnt_lo_u32_b32" | "v_mbcnt_hi_u32_b32" => return self.lanes_below(&name),
            "v_cndmask_b32" => {
                let (no, yes) = (self.signed_word_source(0)?, self.signed_word_source(1)?);
                let mask = self.lane_mask_source(2)?;
                let chosen = self.lane_bit(mask)?;
                let value = self.select(chosen, yes, no)?;
                return self.result(value);
            }
            _ => {}
        }
        if self.binary64(&name)? {
            return Ok(());
        }
        if let Some(value) = self.integer(&name)? {
            return self.result(value);
        }
        if let Some(value) = self.bits(&name)? {
            return self.result(value);
        }
        if let Some(value) = self.float(&name)? {
            return self.result(value);
        }
        Err(self.refusal("has no rule in the wave model"))
    }

    /// A lane-mask source: VOP3's `sources[index]`, VOP2's `VCC`.
    pub fn lane_mask_source(&mut self, index: usize) -> Result<(Word, Word), Error> {
        if self.facts.vop3[self.at] {
            let operand = self.instruction().sources[index];
            return self.read_pair(operand);
        }
        Ok((self.load(self.var.vcc[0])?, self.load(self.var.vcc[1])?))
    }

    /// The modifiers of a VOP3 instruction (none for the others).
    pub fn modifiers(&self) -> (u8, u8, bool, u8) {
        match self.instruction().control {
            Control::Modifiers {
                absolute,
                negate,
                clamp,
                output,
            } => (absolute, negate, clamp, output),
            _ => (0, 0, false, 0),
        }
    }

    fn integer(&mut self, name: &str) -> Result<Option<Word>, Error> {
        let binary = match name {
            "v_mov_b32" => return self.signed_word_source(0).map(Some),
            "v_mul_lo_u32" | "v_mul_lo_i32" => Op::IMul,
            "v_lshl_b32" | "v_lshlrev_b32" => Op::ShiftLeftLogical,
            "v_lshr_b32" | "v_lshrrev_b32" => Op::ShiftRightLogical,
            "v_ashr_i32" | "v_ashrrev_i32" => Op::ShiftRightArithmetic,
            "v_and_b32" => Op::BitwiseAnd,
            "v_or_b32" => Op::BitwiseOr,
            "v_xor_b32" => Op::BitwiseXor,
            "v_min_i32" | "v_max_i32" | "v_min_u32" | "v_max_u32" => {
                let which = match name {
                    "v_min_i32" => GLOp::SMin,
                    "v_max_i32" => GLOp::SMax,
                    "v_min_u32" => GLOp::UMin,
                    _ => GLOp::UMax,
                };
                let (left, right) = (self.source(0)?, self.source(1)?);
                let ty = self.ty.u32;
                return self.ext(which, ty, &[left, right]).map(Some);
            }
            "v_min3_i32" | "v_min3_u32" | "v_max3_i32" | "v_max3_u32" | "v_med3_i32"
            | "v_med3_u32" => return self.three_way(name).map(Some),
            "v_mul_i32_i24" | "v_mul_u32_u24" | "v_mad_i32_i24" | "v_mad_u32_u24" => {
                let signed = name.contains("i32_i24");
                let (left, right) = (self.source(0)?, self.source(1)?);
                let (left, right) = (self.low24(left, signed)?, self.low24(right, signed)?);
                let product = self.uop(Op::IMul, left, right)?;
                if name.starts_with("v_mad") {
                    let added = self.source(2)?;
                    return self.uop(Op::IAdd, product, added).map(Some);
                }
                return Ok(Some(product));
            }
            "v_mul_hi_u32" | "v_mul_hi_i32" | "v_mul_hi_i32_i24" | "v_mul_hi_u32_u24" => {
                return self.multiply_high(name).map(Some);
            }
            "v_sad_u32" => {
                let (left, right, added) = (self.source(0)?, self.source(1)?, self.source(2)?);
                let ty = self.ty.u32;
                let high = self.ext(GLOp::UMax, ty, &[left, right])?;
                let low = self.ext(GLOp::UMin, ty, &[left, right])?;
                let difference = self.uop(Op::ISub, high, low)?;
                return self.uop(Op::IAdd, difference, added).map(Some);
            }
            _ => return Ok(None),
        };
        let (mut left, mut right) = (self.source(0)?, self.source(1)?);
        if name.ends_with("rev_b32") || name.ends_with("rev_i32") {
            (left, right) = (right, left);
        }
        if matches!(
            binary,
            Op::ShiftLeftLogical | Op::ShiftRightLogical | Op::ShiftRightArithmetic
        ) {
            let mask = self.u(31);
            right = self.uop(Op::BitwiseAnd, right, mask)?;
        }
        self.uop(binary, left, right).map(Some)
    }

    /// The low 24 bits, sign-extended when `signed`.
    fn low24(&mut self, value: Word, signed: bool) -> Result<Word, Error> {
        let (zero, width) = (self.u(0), self.u(24));
        let op = if signed {
            Op::BitFieldSExtract
        } else {
            Op::BitFieldUExtract
        };
        let ty = self.ty.u32;
        self.op(op, ty, &[value, zero, width])
    }

    fn multiply_high(&mut self, name: &str) -> Result<Word, Error> {
        let signed = name.contains("_i32");
        let (mut left, mut right) = (self.source(0)?, self.source(1)?);
        if name.ends_with("24") {
            left = self.low24(left, signed)?;
            right = self.low24(right, signed)?;
        }
        let op = if signed {
            Op::SMulExtended
        } else {
            Op::UMulExtended
        };
        let pair = self.b.type_struct([self.ty.u32, self.ty.u32]);
        let both = self.op(op, pair, &[left, right])?;
        let ty = self.ty.u32;
        let high = self.b.composite_extract(ty, None, both, [1]);
        high.map_err(super::core::spirv_error)
    }

    fn three_way(&mut self, name: &str) -> Result<Word, Error> {
        let signed = name.ends_with("i32");
        let (small, large) = match signed {
            true => (GLOp::SMin, GLOp::SMax),
            false => (GLOp::UMin, GLOp::UMax),
        };
        let (a, b, c) = (self.source(0)?, self.source(1)?, self.source(2)?);
        let ty = self.ty.u32;
        match &name[2..5] {
            "min" => {
                let first = self.ext(small, ty, &[a, b])?;
                self.ext(small, ty, &[first, c])
            }
            "max" => {
                let first = self.ext(large, ty, &[a, b])?;
                self.ext(large, ty, &[first, c])
            }
            _ => {
                let low = self.ext(small, ty, &[a, b])?;
                let high = self.ext(large, ty, &[a, b])?;
                let capped = self.ext(small, ty, &[high, c])?;
                self.ext(large, ty, &[low, capped])
            }
        }
    }
}
