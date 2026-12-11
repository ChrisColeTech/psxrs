//! `v_add_f64` (and `v_sub_f64` through VOP3's negate): align the smaller significand, add or
//! subtract, and round once (`round128`). IEEE 754 for infinities, zeros and NaNs.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use super::binary64::{Unpacked, unpack};
use super::binary64_round::round128;
use super::binary64_shift::{shr_low, shr_sticky};
use crate::model::Error;

fn sub32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.i32;
    emitter.op(Op::ISub, ty, &[a, b])
}

fn lt32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.bool;
    emitter.op(Op::SLessThan, ty, &[a, b])
}

impl Emitter<'_> {
    /// The larger-magnitude operand's index, from its exponent then its significand.
    fn bigger(&mut self, (a, b): (&Unpacked, &Unpacked)) -> Result<Word, Error> {
        let exp = lt32(self, b.exp, a.exp)?;
        let equal = {
            let ty = self.ty.bool;
            self.op(Op::IEqual, ty, &[a.exp, b.exp])?
        };
        let sig = self.uge64(a.sig, b.sig)?;
        let tied = self.bool_and(equal, sig)?;
        self.bool_or(exp, tied)
    }

    pub(super) fn add_f64(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        let ua = unpack(self, a)?;
        let ub = unpack(self, b)?;
        let any_nan = self.bool_or(ua.nan, ub.nan)?;
        let both_inf = self.bool_and(ua.inf, ub.inf)?;
        let same_sign = self.eq64(ua.sign, ub.sign)?;
        let big = self.bigger((&ua, &ub))?;

        let big_sig = self.u64sel(big, ua.sig, ub.sig)?;
        let small_sig = self.u64sel(big, ub.sig, ua.sig)?;
        let big_exp = self.i32sel(big, ua.exp, ub.exp)?;
        let small_exp = self.i32sel(big, ub.exp, ua.exp)?;
        let big_sign = self.u64sel(big, ua.sign, ub.sign)?;
        let small_sign = self.u64sel(big, ub.sign, ua.sign)?;

        let difference = sub32(self, big_exp, small_exp)?;
        let diff = self.u64_of_i32(difference)?;
        let three = self.pre.three64;
        let big_fixed = self.u64shift(Op::ShiftLeftLogical, big_sig, three)?;
        let small_fixed = self.u64shift(Op::ShiftLeftLogical, small_sig, three)?;

        let zero_diff = self.eq64(diff, self.pre.zero64)?;
        let far = self.uge64(diff, self.pre.c64)?;
        let shifted = shr_low(self, self.pre.zero64, small_fixed, diff)?;
        let lost = shr_sticky(self, self.pre.zero64, small_fixed, diff)?;
        let near = self.u64sel(zero_diff, small_fixed, shifted)?;
        let near_sticky = self.bool_sel(zero_diff, self.pre.false_bool, lost)?;
        let small_fixed = self.u64sel(far, self.pre.zero64, near)?;
        let any_small = self.nonzero64(small_sig)?;
        let sticky = self.bool_sel(far, any_small, near_sticky)?;

        let same = self.eq64(big_sign, small_sign)?;
        let one = self.pre.one64;
        let borrowed = self.u64add(small_fixed, one)?;
        let opposite_above = self.u64sub(big_fixed, borrowed)?;
        let opposite_exact = self.u64sub(big_fixed, small_fixed)?;
        let opposite = self.u64sel(sticky, opposite_above, opposite_exact)?;
        let not_same = {
            let ty = self.ty.bool;
            self.op(Op::LogicalNot, ty, &[same])?
        };
        let below = self.bool_and(not_same, sticky)?;
        let sum = self.u64add(big_fixed, small_fixed)?;
        let value = self.u64sel(same, sum, opposite)?;

        let nothing = {
            let zero = self.eq64(value, self.pre.zero64)?;
            let not_below = {
                let ty = self.ty.bool;
                self.op(Op::LogicalNot, ty, &[below])?
            };
            self.bool_and(zero, not_below)?
        };

        let shift = self.pre.c1078_i;
        let elsb = sub32(self, big_exp, shift)?;
        let rounded = round128(self, big_sign, self.pre.zero64, value, elsb, below)?;
        let rounded = self.u64sel(nothing, self.pre.zero64, rounded)?;

        let zero_sign = self.u64and(ua.sign, ub.sign)?;
        let when_b_zero = self.u64sel(ua.zero, zero_sign, a)?;
        let mut result = rounded;
        result = self.u64sel(ua.zero, b, result)?;
        result = self.u64sel(ub.zero, when_b_zero, result)?;
        result = self.u64sel(ua.inf, a, result)?;
        result = self.u64sel(ub.inf, b, result)?;
        let either_inf = self.bool_or(ua.inf, ub.inf)?;
        let inf_value = self.u64sel(same_sign, a, self.pre.qnan)?;
        result = self.u64sel(both_inf, inf_value, result)?;
        let _ = either_inf;
        self.u64sel(any_nan, self.pre.qnan, result)
    }
}
