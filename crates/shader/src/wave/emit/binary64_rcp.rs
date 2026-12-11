//! `v_rcp_f64`: 1/x, correctly rounded. The significand's reciprocal is the long division
//! `floor(2^105 / m)` (54 restoring steps), then rounded once from its exact remainder. A
//! subnormal result is rounded from that same exact quotient, so there is no double rounding.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use super::binary64::unpack;
use super::binary64_shift::low6;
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
    pub(super) fn rcp_f64(&mut self, value: Word) -> Result<Word, Error> {
        let u = unpack(self, value)?;
        let raw = self.u64shift(Op::ShiftRightLogical, value, self.pre.c52)?;
        let raw = self.u64and(raw, self.pre.mask7ff)?;
        let raw_zero = self.eq64(raw, self.pre.zero64)?;
        let has_sig = self.nonzero64(u.sig)?;
        let subnormal = self.bool_and(raw_zero, has_sig)?;

        let p = msb(self, u.sig)?;
        let p_i = self.i32_of_u32(p)?;
        let fifty_two = self.pre.c52_i;
        let k = sub32(self, fifty_two, p_i)?;
        let k_u = self.u64_of_i32(k)?;
        let norm_sig = self.u64shift(Op::ShiftLeftLogical, u.sig, k_u)?;
        let norm_exp = sub32(self, self.pre.one_i, k)?;
        let m = self.u64sel(subnormal, norm_sig, u.sig)?;
        let ex = self.i32sel(subnormal, norm_exp, u.exp)?;

        // floor(2^105 / m) with its remainder, one restoring step for each quotient bit.
        let mut r = self.pre.c51;
        let mut q = self.pre.zero64;
        let one = self.pre.one64;
        let zero = self.pre.zero64;
        for _ in 0..54 {
            let doubled_r = self.u64shift(Op::ShiftLeftLogical, r, one)?;
            let doubled_q = self.u64shift(Op::ShiftLeftLogical, q, one)?;
            let fits = self.uge64(doubled_r, m)?;
            let remainder = self.u64sub(doubled_r, m)?;
            r = self.u64sel(fits, remainder, doubled_r)?;
            let bit = self.u64sel(fits, one, zero)?;
            q = self.u64or(doubled_q, bit)?;
        }

        // The 53-bit reciprocal, rounded (normal results).
        let twice = self.u64shift(Op::ShiftLeftLogical, r, one)?;
        let above = self.ugt64(twice, m)?;
        let tied = self.eq64(twice, m)?;
        let odd_bits = self.u64and(q, one)?;
        let odd = self.nonzero64(odd_bits)?;
        let tie_up = self.bool_and(tied, odd)?;
        let up = self.bool_or(above, tie_up)?;
        let add = self.u64sel(up, one, zero)?;
        let rounded = self.u64add(q, add)?;
        let mut field = sub32(self, self.pre.c2045_i, ex)?;

        // Subnormal result: round the exact quotient at 2^-1074.
        let shift = sub32(self, self.pre.one_i, field)?;
        let far = self.test(Op::SGreaterThanEqual, shift, self.pre.c54_i)?;
        let shift_u = self.u64_of_i32(shift)?;
        let shift6 = low6(self, shift_u)?;
        let mask = {
            let one = self.pre.one64;
            let raised = self.u64shift(Op::ShiftLeftLogical, one, shift6)?;
            self.u64sub(raised, one)?
        };
        let qmod = self.u64and(q, mask)?;
        let one_shift = self.u64sub(shift_u, one)?;
        let one_shift6 = low6(self, one_shift)?;
        let half = self.u64shift(Op::ShiftLeftLogical, one, one_shift6)?;
        let frac = self.u64shift(Op::ShiftRightLogical, q, shift6)?;
        let over_half = self.ugt64(qmod, half)?;
        let at_half = self.eq64(qmod, half)?;
        let remainder = self.nonzero64(r)?;
        let odd_bits = self.u64and(frac, one)?;
        let odd = self.nonzero64(odd_bits)?;
        let tie = self.bool_or(remainder, odd)?;
        let exact_up = self.bool_and(at_half, tie)?;
        let up = self.bool_or(over_half, exact_up)?;
        let add = self.u64sel(up, one, zero)?;
        let frac = self.u64add(frac, add)?;
        let smallest = self.pre.bit52;
        let carried = self.uge64(frac, smallest)?;
        let frac = self.u64sel(carried, zero, frac)?;
        let first = self.u64sel(carried, smallest, zero)?;
        let magnitude = self.u64or(first, frac)?;
        let subnormal = self.u64or(u.sign, magnitude)?;
        let subnormal = self.u64sel(far, u.sign, subnormal)?;

        // Normal result.
        let bumped = self.uge64(rounded, self.pre.bit53)?;
        let shrunk = self.u64shift(Op::ShiftRightLogical, rounded, one)?;
        let q53 = self.u64sel(bumped, shrunk, rounded)?;
        let bump = self.i32sel(bumped, self.pre.one_i, self.pre.zero_i)?;
        field = add32(self, field, bump)?;
        let field_u = self.u64_of_i32(field)?;
        let field_u = self.u64shift(Op::ShiftLeftLogical, field_u, self.pre.c52)?;
        let mantissa = self.u64and(q53, self.pre.frac)?;
        let magnitude = self.u64or(field_u, mantissa)?;
        let normal = self.u64or(u.sign, magnitude)?;
        let over = self.test(Op::SGreaterThanEqual, field, self.pre.c7ff_i)?;
        let infinity = self.u64or(u.sign, self.pre.inf)?;
        let normal = self.u64sel(over, infinity, normal)?;
        let tiny = self.test(Op::SLessThanEqual, field, self.pre.zero_i)?;
        let finite = self.u64sel(tiny, subnormal, normal)?;

        let at_zero = self.u64sel(u.zero, infinity, finite)?;
        let at_zero = self.u64sel(u.inf, u.sign, at_zero)?;
        self.u64sel(u.nan, self.pre.qnan, at_zero)
    }
}
