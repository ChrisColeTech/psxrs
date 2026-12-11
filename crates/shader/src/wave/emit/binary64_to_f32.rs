//! `v_cvt_f32_f64`: the 53-bit significand rounded to the nearest f32, ties to even, with the
//! subnormal range rounded from the exact significand at 2^-149.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use super::binary64::unpack;
use crate::model::Error;

fn add32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.i32;
    emitter.op(Op::IAdd, ty, &[a, b])
}

fn sub32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.i32;
    emitter.op(Op::ISub, ty, &[a, b])
}

fn msb(emitter: &mut Emitter<'_>, value: Word) -> Result<Word, Error> {
    let ty = emitter.ty.u32;
    emitter.ext(GLOp::FindUMsb, ty, &[value])
}

impl Emitter<'_> {
    pub(super) fn cvt_f32_f64(&mut self, value: Word) -> Result<Word, Error> {
        let u = unpack(self, value)?;
        let sign = self.u64shift(Op::ShiftRightLogical, u.sign, self.pre.c32)?;
        let sign = self.u32_of_u64(sign)?;
        let inf_word = self.uop(Op::BitwiseOr, sign, self.pre.inf32)?;
        let p = msb(self, u.sig)?;
        let p_i = self.i32_of_u32(p)?;
        let twenty_six = self.pre.c26_i;
        let p64 = self.u64_of_i32(p_i)?;
        let down = self.uge64(p64, self.pre.c26)?;
        let down_i = sub32(self, p_i, twenty_six)?;
        let up_i = sub32(self, twenty_six, p_i)?;
        let shift = self.u64_of_i32(down_i)?;
        let up_shift = self.u64_of_i32(up_i)?;
        let down_work = self.u64shift(Op::ShiftRightLogical, u.sig, shift)?;
        let one = self.pre.one64;
        let raised = self.u64shift(Op::ShiftLeftLogical, one, shift)?;
        let mask = self.u64sub(raised, one)?;
        let lost = self.u64and(u.sig, mask)?;
        let down_sticky = self.nonzero64(lost)?;
        let up_work = self.u64shift(Op::ShiftLeftLogical, u.sig, up_shift)?;
        let work = self.u64sel(down, down_work, up_work)?;
        let three = self.pre.three64;
        let two = self.pre.two64;
        let sig = self.u64shift(Op::ShiftRightLogical, work, three)?;
        let guard = {
            let bit = self.u64shift(Op::ShiftRightLogical, work, two)?;
            let masked = self.u64and(bit, one)?;
            self.nonzero64(masked)?
        };
        let round = {
            let bit = self.u64shift(Op::ShiftRightLogical, work, one)?;
            let masked = self.u64and(bit, one)?;
            self.nonzero64(masked)?
        };
        let low = self.u64and(work, one)?;
        let low_bit = self.nonzero64(low)?;
        let sticky = self.bool_or(down_sticky, low_bit)?;
        let odd_bits = self.u64and(sig, one)?;
        let odd = self.nonzero64(odd_bits)?;
        let tail = self.bool_or(round, sticky)?;
        let tail = self.bool_or(tail, odd)?;
        let increment = self.bool_and(guard, tail)?;
        let amount = self.u64sel(increment, one, self.pre.zero64)?;
        let sig = self.u64add(sig, amount)?;
        let unbiassed = sub32(self, u.exp, self.pre.c1075_i)?;
        let mut e = add32(self, p_i, unbiassed)?;
        let bumped = self.uge64(sig, self.pre.bit24)?;
        let shrunk = self.u64shift(Op::ShiftRightLogical, sig, one)?;
        let sig = self.u64sel(bumped, shrunk, sig)?;
        let bump = self.i32sel(bumped, self.pre.one_i, self.pre.zero_i)?;
        e = add32(self, e, bump)?;

        let biased = add32(self, e, self.pre.c127_i)?;
        let biased = self.u64_of_i32(biased)?;
        let biased = self.u32_of_u64(biased)?;
        let biased = self.uop(Op::ShiftLeftLogical, biased, self.pre.c23_32)?;
        let low = self.u64and(sig, self.pre.frac23)?;
        let low = self.u32_of_u64(low)?;
        let normal = self.uop(Op::BitwiseOr, sign, biased)?;
        let normal = self.uop(Op::BitwiseOr, normal, low)?;

        // Subnormal f32: the exact significand rounded at 2^-149.
        let shift_i = sub32(self, self.pre.c926_i, u.exp)?;
        let shift_u = self.u64_of_i32(shift_i)?;
        let far = self.test(Op::SGreaterThanEqual, shift_i, self.pre.c64_i)?;
        let q = self.u64shift(Op::ShiftRightLogical, u.sig, shift_u)?;
        let below_one = self.u64sub(shift_u, one)?;
        let half = {
            let bit = self.u64shift(Op::ShiftRightLogical, u.sig, below_one)?;
            let masked = self.u64and(bit, one)?;
            self.nonzero64(masked)?
        };
        let above = self.u64shift(Op::ShiftLeftLogical, one, below_one)?;
        let rest_mask = self.u64sub(above, one)?;
        let rest = self.u64and(u.sig, rest_mask)?;
        let rest = self.nonzero64(rest)?;
        let odd_bits = self.u64and(q, one)?;
        let odd = self.nonzero64(odd_bits)?;
        let tail = self.bool_or(rest, odd)?;
        let up = self.bool_and(half, tail)?;
        let add = self.u64sel(up, one, self.pre.zero64)?;
        let rounded = self.u64add(q, add)?;
        let positive = self.test(Op::SGreaterThan, shift_i, self.pre.zero_i)?;
        let left_shift = sub32(self, self.pre.zero_i, shift_i)?;
        let left_amount = self.u64_of_i32(left_shift)?;
        let left = self.u64shift(Op::ShiftLeftLogical, u.sig, left_amount)?;
        let delayed = self.u64sel(positive, rounded, left)?;
        let delayed = self.u64sel(far, self.pre.zero64, delayed)?;
        let low = self.u64and(delayed, self.pre.frac23)?;
        let low = self.u32_of_u64(low)?;
        let subnormal = self.uop(Op::BitwiseOr, sign, low)?;

        let under = self.test(Op::SLessThan, e, self.pre.minus126_i)?;
        let over = self.test(Op::SGreaterThan, e, self.pre.c127_i)?;
        let value = self.u32_sel(under, subnormal, normal)?;
        let value = self.u32_sel(over, inf_word, value)?;
        let value = self.u32_sel(u.inf, inf_word, value)?;
        let value = self.u32_sel(u.zero, sign, value)?;
        self.u32_sel(u.nan, self.pre.qnan32, value)
    }

    fn u32_sel(&mut self, pick: Word, yes: Word, no: Word) -> Result<Word, Error> {
        let ty = self.ty.u32;
        self.op(Op::Select, ty, &[pick, yes, no])
    }
}
