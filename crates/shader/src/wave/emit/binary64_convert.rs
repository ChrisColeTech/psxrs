//! `v_cvt_f64_i32`, `v_cvt_f64_u32`, `v_cvt_f64_f32` (exact) and `v_cvt_f32_f64`
//! (round to nearest even). The 32-bit values are exact in binary64.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use super::binary64_round::round128;
use crate::model::Error;

fn sub32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.i32;
    emitter.op(Op::ISub, ty, &[a, b])
}

fn msb(emitter: &mut Emitter<'_>, value: Word) -> Result<Word, Error> {
    let ty = emitter.ty.u32;
    emitter.ext(GLOp::FindUMsb, ty, &[value])
}

impl Emitter<'_> {
    /// `v_cvt_f64_i32`/`_u32`: exact.
    pub(super) fn cvt_f64_int(&mut self, word: Word, signed: bool) -> Result<Word, Error> {
        let zero_i = self.pre.zero32;
        let magnitude = if signed {
            let negative = self.test(Op::SLessThan, word, zero_i)?;
            let negated = self.uop(Op::ISub, zero_i, word)?;
            self.select(negative, negated, word)?
        } else {
            word
        };
        let sign = if signed {
            let negative = self.test(Op::SLessThan, word, zero_i)?;
            let sign_bit = self.pre.sign;
            let zero64 = self.pre.zero64;
            self.u64sel(negative, sign_bit, zero64)?
        } else {
            self.pre.zero64
        };
        let magnitude = self.u64_of_u32(magnitude)?;
        let zero = self.eq64(magnitude, self.pre.zero64)?;
        let p = msb(self, magnitude)?;
        let p_i = self.i32_of_u32(p)?;
        let fifty_two = self.pre.c52_i;
        let shift = sub32(self, fifty_two, p_i)?;
        let shift = self.u64_of_i32(shift)?;
        let sig = self.u64shift(Op::ShiftLeftLogical, magnitude, shift)?;
        let elsb = sub32(self, p_i, fifty_two)?;
        let none = self.pre.false_bool;
        let zero64 = self.pre.zero64;
        let value = round128(self, sign, zero64, sig, elsb, none)?;
        self.u64sel(zero, sign, value)
    }

    /// `v_cvt_f64_f32`: a f32 widened exactly.
    pub(super) fn cvt_f64_f32(&mut self, word: Word) -> Result<Word, Error> {
        let bits = self.u64_of_u32(word)?;
        let sign = self.u64and(bits, self.pre.bit31)?;
        let sign = self.u64shift(Op::ShiftLeftLogical, sign, self.pre.c32)?;
        let exponent = self.uop(Op::ShiftRightLogical, word, self.pre.c23_32)?;
        let exponent = self.uop(Op::BitwiseAnd, exponent, self.pre.maskff)?;
        let fraction = self.uop(Op::BitwiseAnd, word, self.pre.frac23_32)?;
        let is_top = self.test(Op::IEqual, exponent, self.pre.maskff)?;
        let has_fraction = self.test(Op::INotEqual, fraction, self.pre.zero32)?;
        let no_fraction = {
            let ty = self.ty.bool;
            self.op(Op::LogicalNot, ty, &[has_fraction])?
        };
        let nan = self.bool_and(is_top, has_fraction)?;
        let inf = self.bool_and(is_top, no_fraction)?;
        let zero_raw = self.test(Op::IEqual, exponent, self.pre.zero32)?;
        let zero = self.bool_and(zero_raw, no_fraction)?;

        let fraction64 = self.u64_of_u32(fraction)?;
        let p = msb(self, fraction64)?;
        let p_i = self.i32_of_u32(p)?;
        let fifty_two = self.pre.c52_i;
        let shift = sub32(self, fifty_two, p_i)?;
        let shift = self.u64_of_i32(shift)?;
        let sub_sig = self.u64shift(Op::ShiftLeftLogical, fraction64, shift)?;
        let sub_elsb = sub32(self, p_i, self.pre.c201_i)?;
        let none = self.pre.false_bool;
        let zero64 = self.pre.zero64;
        let subnormal = round128(self, sign, zero64, sub_sig, sub_elsb, none)?;

        let hidden = self.uop(Op::BitwiseOr, fraction, self.pre.bit23_32)?;
        let hidden = self.u64_of_u32(hidden)?;
        let nine = self.pre.c29;
        let normal_sig = self.u64shift(Op::ShiftLeftLogical, hidden, nine)?;
        let exponent_i = self.i32_of_u32(exponent)?;
        let normal_elsb = sub32(self, exponent_i, self.pre.c179_i)?;
        let zero64 = self.pre.zero64;
        let normal = round128(self, sign, zero64, normal_sig, normal_elsb, none)?;

        let value = self.u64sel(zero_raw, subnormal, normal)?;
        let value = self.u64sel(zero, sign, value)?;
        let inf_value = self.u64or(sign, self.pre.inf)?;
        let value = self.u64sel(inf, inf_value, value)?;
        self.u64sel(nan, self.pre.qnan, value)
    }
}
