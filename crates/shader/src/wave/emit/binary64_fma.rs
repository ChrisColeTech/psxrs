//! `v_fma_f64`: the exact product plus the addend, rounded once. The product is 106 bits and
//! the addend is aligned exactly when that leaves both within 192 bits; when the addend is far
//! below, the dropped bits are the sticky. `round_wide` rounds the 192-bit sum once.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use super::binary64::unpack;
use super::binary64_mul::mul64;
use super::binary64_round::round128;
use super::binary64_wide::{pick, shl, shr};
use super::binary64_wide_bits::{add, ge, gt, sub};
use super::binary64_wide_round::round;
use crate::model::Error;

fn add32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.i32;
    emitter.op(Op::IAdd, ty, &[a, b])
}

fn sub32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.i32;
    emitter.op(Op::ISub, ty, &[a, b])
}

fn ge32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.bool;
    emitter.op(Op::SGreaterThanEqual, ty, &[a, b])
}

fn msb(emitter: &mut Emitter<'_>, value: Word) -> Result<Word, Error> {
    let ty = emitter.ty.u32;
    emitter.ext(GLOp::FindUMsb, ty, &[value])
}

fn msb128(emitter: &mut Emitter<'_>, high: Word, low: Word) -> Result<Word, Error> {
    let u32_ty = emitter.ty.u32;
    let high_msb = emitter.ext(GLOp::FindUMsb, u32_ty, &[high])?;
    let low_msb = emitter.ext(GLOp::FindUMsb, u32_ty, &[low])?;
    let sixty_four = emitter.pre.c64_32;
    let raised = emitter.uop(Op::IAdd, high_msb, sixty_four)?;
    let high_set = emitter.nonzero64(high)?;
    let picked = emitter.op(Op::Select, u32_ty, &[high_set, raised, low_msb])?;
    emitter.i32_of_u32(picked)
}

impl Emitter<'_> {
    pub(super) fn fma_f64(&mut self, a: Word, b: Word, c: Word) -> Result<Word, Error> {
        let ua = unpack(self, a)?;
        let ub = unpack(self, b)?;
        let uc = unpack(self, c)?;
        let nan_ab = self.bool_or(ua.nan, ub.nan)?;
        let any_nan = self.bool_or(nan_ab, uc.nan)?;
        let psign = self.u64xor(ua.sign, ub.sign)?;
        let pinf = self.bool_or(ua.inf, ub.inf)?;
        let pzero = self.bool_or(ua.zero, ub.zero)?;
        let (ph, pl) = mul64(self, ua.sig, ub.sig)?;
        let exponent = add32(self, ua.exp, ub.exp)?;
        let pe = sub32(self, exponent, self.pre.c2150_i)?;
        let ce = sub32(self, uc.exp, self.pre.c1075_i)?;
        let product_msb = msb128(self, ph, pl)?;
        let p_mag = add32(self, product_msb, pe)?;
        let addend_msb = msb(self, uc.sig)?;
        let c_mag = add32(self, addend_msb, ce)?;
        let product_dominant = ge32(self, p_mag, c_mag)?;

        let base_sign = self.u64sel(product_dominant, psign, uc.sign)?;
        let other_sign = self.u64sel(product_dominant, uc.sign, psign)?;
        let zero = self.pre.zero64;
        let product3 = (zero, ph, pl);
        let addend3 = (zero, zero, uc.sig);
        let base3 = pick(self, product_dominant, product3, addend3)?;
        let other3 = pick(self, product_dominant, addend3, product3)?;
        let ce_minus_pe = sub32(self, ce, pe)?;
        let pe_minus_ce = sub32(self, pe, ce)?;
        let difference = self.i32sel(product_dominant, ce_minus_pe, pe_minus_ce)?;
        let e = self.i32sel(product_dominant, pe, ce)?;

        // Align: a nonnegative difference shifts the addend left; a small negative one shifts
        // the base left instead so no bit is lost; a large negative one drops the addend's low
        // bits into the sticky.
        let three = self.pre.three64;
        let base = shl(self, base3, three)?;
        let other_raw = shl(self, other3, three)?;
        let zero_i = self.pre.zero_i;
        let positive = {
            let ty = self.ty.bool;
            self.op(Op::SGreaterThanEqual, ty, &[difference, zero_i])?
        };
        let near = {
            let minus_eighty = self.pre.minus80_i;
            let ty = self.ty.bool;
            self.op(Op::SGreaterThanEqual, ty, &[difference, minus_eighty])?
        };
        let not_positive = {
            let ty = self.ty.bool;
            self.op(Op::LogicalNot, ty, &[positive])?
        };
        let near = self.bool_and(near, not_positive)?;
        let far = {
            let ty = self.ty.bool;
            self.op(Op::LogicalNot, ty, &[near])?
        };
        let distance = self.u64_of_i32(difference)?;
        let negative_difference = sub32(self, zero_i, difference)?;
        let magnitude = self.u64_of_i32(negative_difference)?;
        let left_other = shl(self, other_raw, distance)?;
        let left_base = shl(self, base, magnitude)?;
        let (shrunk, sticky) = shr(self, other_raw, magnitude)?;
        let base = pick(self, near, left_base, base)?;
        let shifted_e = add32(self, e, difference)?;
        let e = self.i32sel(near, shifted_e, e)?;
        let near_or_far = pick(self, near, other_raw, shrunk)?;
        let other = pick(self, positive, left_other, near_or_far)?;
        let below = self.bool_sel(far, sticky, self.pre.false_bool)?;

        let same = self.eq64(base_sign, other_sign)?;
        let one = self.pre.one64;
        let sum = add(self, base, other)?;
        let greater = gt(self, other, base)?;
        let equal = ge(self, other, base)?;
        let other_larger = self.bool_sel(below, equal, greater)?;
        let other_above = sub(self, other, base)?;
        let base_above = sub(self, base, other)?;
        let minus_one = (zero, zero, one);
        let borrowed = sub(self, base_above, minus_one)?;
        let base_branch = pick(self, below, borrowed, base_above)?;
        let opposite = pick(self, other_larger, other_above, base_branch)?;
        let sign = self.u64sel(other_larger, other_sign, base_sign)?;
        let result = pick(self, same, sum, opposite)?;
        let sign = self.u64sel(same, base_sign, sign)?;

        let none = {
            let high_middle = self.u64or(result.0, result.1)?;
            let both = self.u64or(high_middle, result.2)?;
            self.eq64(both, zero)?
        };
        let not_below = {
            let ty = self.ty.bool;
            self.op(Op::LogicalNot, ty, &[below])?
        };
        let nothing = self.bool_and(none, not_below)?;
        let signed_zero = self.u64sel(same, base_sign, zero)?;
        let three_i = self.pre.c3_i;
        let elsb = sub32(self, e, three_i)?;
        let general = round(self, sign, result, elsb, below)?;
        let general = self.u64sel(nothing, signed_zero, general)?;

        // The special values, in the ISA's order.
        let product_only = round128(self, psign, ph, pl, pe, self.pre.false_bool)?;
        let mut value = general;
        value = self.u64sel(uc.zero, product_only, value)?;
        let zero_zero = self.u64and(psign, uc.sign)?;
        let when_product_zero = self.u64sel(uc.zero, zero_zero, c)?;
        value = self.u64sel(pzero, when_product_zero, value)?;
        value = self.u64sel(uc.inf, c, value)?;
        let signs_differ = {
            let same_sign = self.eq64(uc.sign, psign)?;
            let ty = self.ty.bool;
            self.op(Op::LogicalNot, ty, &[same_sign])?
        };
        let opposite_inf = self.bool_and(uc.inf, signs_differ)?;
        let bad_inf = self.bool_or(pzero, opposite_inf)?;
        let pinf_value = self.u64or(psign, self.pre.inf)?;
        let pinf_value = self.u64sel(bad_inf, self.pre.qnan, pinf_value)?;
        value = self.u64sel(pinf, pinf_value, value)?;
        self.u64sel(any_nan, self.pre.qnan, value)
    }
}
