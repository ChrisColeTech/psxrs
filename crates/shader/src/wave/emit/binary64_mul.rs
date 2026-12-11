//! `v_mul_f64`: the 53 x 53-bit significands multiply exactly into 106 bits (`mul64`), then
//! `round128` rounds once. IEEE 754 for infinities, zeros and NaNs.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use super::binary64::unpack;
use super::binary64_round::round128;
use crate::model::Error;

fn add32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.i32;
    emitter.op(Op::IAdd, ty, &[a, b])
}

fn sub32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.i32;
    emitter.op(Op::ISub, ty, &[a, b])
}

/// The exact 106-bit product of two 53-bit significands as `(high, low)`.
pub(super) fn mul64(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<(Word, Word), Error> {
    let thirty_two = emitter.pre.c32;
    let mask = emitter.pre.mask32;
    let al = emitter.u64and(a, mask)?;
    let ah = emitter.u64shift(Op::ShiftRightLogical, a, thirty_two)?;
    let bl = emitter.u64and(b, mask)?;
    let bh = emitter.u64shift(Op::ShiftRightLogical, b, thirty_two)?;
    let ll = emitter.u64mul(al, bl)?;
    let lh = emitter.u64mul(al, bh)?;
    let hl = emitter.u64mul(ah, bl)?;
    let hh = emitter.u64mul(ah, bh)?;
    let ll_low = emitter.u64and(ll, mask)?;
    let ll_high = emitter.u64shift(Op::ShiftRightLogical, ll, thirty_two)?;
    let lh_low = emitter.u64and(lh, mask)?;
    let lh_high = emitter.u64shift(Op::ShiftRightLogical, lh, thirty_two)?;
    let hl_low = emitter.u64and(hl, mask)?;
    let hl_high = emitter.u64shift(Op::ShiftRightLogical, hl, thirty_two)?;
    let mid = emitter.u64add(ll_high, lh_low)?;
    let mid = emitter.u64add(mid, hl_low)?;
    let low = {
        let shifted = emitter.u64shift(Op::ShiftLeftLogical, mid, thirty_two)?;
        emitter.u64or(shifted, ll_low)?
    };
    let high = {
        let sum = emitter.u64add(hh, lh_high)?;
        let sum = emitter.u64add(sum, hl_high)?;
        let carry = emitter.u64shift(Op::ShiftRightLogical, mid, thirty_two)?;
        emitter.u64add(sum, carry)?
    };
    Ok((high, low))
}

impl Emitter<'_> {
    pub(super) fn mul_f64(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        let ua = unpack(self, a)?;
        let ub = unpack(self, b)?;
        let sign = self.u64xor(ua.sign, ub.sign)?;
        let (high, low) = mul64(self, ua.sig, ub.sig)?;
        let exponent = add32(self, ua.exp, ub.exp)?;
        let elsb = sub32(self, exponent, self.pre.c2150_i)?;
        let product = round128(self, sign, high, low, elsb, self.pre.false_bool)?;

        let any_nan = self.bool_or(ua.nan, ub.nan)?;
        let any_inf = self.bool_or(ua.inf, ub.inf)?;
        let any_zero = self.bool_or(ua.zero, ub.zero)?;
        let inf_value = self.u64or(sign, self.pre.inf)?;
        let inf_value = self.u64sel(any_zero, self.pre.qnan, inf_value)?;
        let mut result = product;
        result = self.u64sel(any_zero, sign, result)?;
        result = self.u64sel(any_inf, inf_value, result)?;
        self.u64sel(any_nan, self.pre.qnan, result)
    }
}
