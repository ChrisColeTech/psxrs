//! Rounds a 192-bit fixed-point value to binary64, ties to even: the last step of the fused
//! multiply-add. `elsb` is the value's least significant bit's binary exponent.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use super::binary64_wide::{Wide, shl, shr, wide_msb};
use super::binary64_wide_bits::{below, bit};
use crate::model::Error;

pub(super) fn round(
    emitter: &mut Emitter<'_>,
    sign: Word,
    value: Wide,
    elsb: Word,
    sticky_in: Word,
) -> Result<Word, Error> {
    let zero_i = emitter.pre.zero_i;
    let one_i = emitter.pre.one_i;
    let p = wide_msb(emitter, value)?;
    let e = {
        let ty = emitter.ty.i32;
        emitter.op(Op::IAdd, ty, &[p, elsb])?
    };
    let low_limit = emitter.pre.minus1022_i;
    let high_limit = emitter.pre.c1024_i;
    let is_normal = {
        let ty = emitter.ty.bool;
        emitter.op(Op::SGreaterThanEqual, ty, &[e, low_limit])?
    };
    let too_big = {
        let ty = emitter.ty.bool;
        emitter.op(Op::SGreaterThanEqual, ty, &[e, high_limit])?
    };
    let fifty_five = emitter.pre.c55_i;
    let p_ge = {
        let ty = emitter.ty.bool;
        emitter.op(Op::SGreaterThanEqual, ty, &[p, fifty_five])?
    };
    let down_i = {
        let ty = emitter.ty.i32;
        emitter.op(Op::ISub, ty, &[p, fifty_five])?
    };
    let up_i = {
        let ty = emitter.ty.i32;
        emitter.op(Op::ISub, ty, &[fifty_five, p])?
    };
    let down = emitter.u64_of_i32(down_i)?;
    let up = emitter.u64_of_i32(up_i)?;
    let (down_value, down_lost) = shr(emitter, value, down)?;
    let up_value = shl(emitter, value, up)?;
    let work = emitter.u64sel(p_ge, down_value.2, up_value.2)?;
    let no = emitter.pre.false_bool;
    let dropped = emitter.bool_sel(p_ge, down_lost, no)?;
    let dropped = emitter.bool_or(dropped, sticky_in)?;
    let three = emitter.pre.three64;
    let two = emitter.pre.two64;
    let one = emitter.pre.one64;
    let sig = emitter.u64shift(Op::ShiftRightLogical, work, three)?;
    let guard = {
        let bit = emitter.u64shift(Op::ShiftRightLogical, work, two)?;
        let masked = emitter.u64and(bit, one)?;
        emitter.nonzero64(masked)?
    };
    let round = {
        let bit = emitter.u64shift(Op::ShiftRightLogical, work, one)?;
        let masked = emitter.u64and(bit, one)?;
        emitter.nonzero64(masked)?
    };
    let low = emitter.u64and(work, one)?;
    let low_sticky = emitter.nonzero64(low)?;
    let sticky = emitter.bool_or(dropped, low_sticky)?;
    let odd_bits = emitter.u64and(sig, one)?;
    let odd = emitter.nonzero64(odd_bits)?;
    let tail = emitter.bool_or(round, sticky)?;
    let tail = emitter.bool_or(tail, odd)?;
    let increment = emitter.bool_and(guard, tail)?;
    let amount = emitter.u64sel(increment, one, emitter.pre.zero64)?;
    let sig = emitter.u64add(sig, amount)?;
    let bumped = emitter.uge64(sig, emitter.pre.bit53)?;
    let shrunk = emitter.u64shift(Op::ShiftRightLogical, sig, one)?;
    let sig = emitter.u64sel(bumped, shrunk, sig)?;
    let bump = emitter.i32sel(bumped, one_i, zero_i)?;
    let e = {
        let ty = emitter.ty.i32;
        emitter.op(Op::IAdd, ty, &[e, bump])?
    };
    let over = {
        let ty = emitter.ty.bool;
        emitter.op(Op::SGreaterThanEqual, ty, &[e, high_limit])?
    };
    let field_i = {
        let ty = emitter.ty.i32;
        emitter.op(Op::IAdd, ty, &[e, emitter.pre.c1023_i])?
    };
    let field = emitter.u64_of_i32(field_i)?;
    let field = emitter.u64shift(Op::ShiftLeftLogical, field, emitter.pre.c52)?;
    let frac = emitter.u64and(sig, emitter.pre.frac)?;
    let magnitude = emitter.u64or(field, frac)?;
    let normal_value = emitter.u64or(sign, magnitude)?;
    let infinity = emitter.u64or(sign, emitter.pre.inf)?;
    let normal_value = emitter.u64sel(over, infinity, normal_value)?;

    let two_elsb = emitter.pre.c1074_i;
    let normal_lsb = {
        let ty = emitter.ty.i32;
        emitter.op(Op::IAdd, ty, &[elsb, two_elsb])?
    };
    let shift = {
        let ty = emitter.ty.i32;
        emitter.op(Op::ISub, ty, &[zero_i, normal_lsb])?
    };
    let positive = {
        let ty = emitter.ty.bool;
        emitter.op(Op::SGreaterThan, ty, &[shift, zero_i])?
    };
    let shift_u = emitter.u64_of_i32(shift)?;
    let magnitude = emitter.u64sel(positive, shift_u, emitter.pre.zero64)?;
    let (shifted, _lost) = shr(emitter, value, magnitude)?;
    let q = shifted.2;
    let below_one = emitter.u64sub(magnitude, one)?;
    let half = bit(emitter, value, below_one)?;
    let rest = below(emitter, value, below_one)?;
    let rest = emitter.bool_or(rest, sticky_in)?;
    let odd_bits = emitter.u64and(q, one)?;
    let odd = emitter.nonzero64(odd_bits)?;
    let tail = emitter.bool_or(rest, odd)?;
    let up = emitter.bool_and(half, tail)?;
    let amount = emitter.u64sel(up, one, emitter.pre.zero64)?;
    let q = emitter.u64add(q, amount)?;
    let smallest = emitter.pre.bit52;
    let carried = emitter.uge64(q, smallest)?;
    let q = emitter.u64sel(carried, emitter.pre.zero64, q)?;
    let exp = emitter.u64sel(carried, smallest, emitter.pre.zero64)?;
    let magnitude = emitter.u64or(exp, q)?;
    let subnormal = emitter.u64or(sign, magnitude)?;
    let huge = {
        let ty = emitter.ty.bool;
        emitter.op(Op::SGreaterThanEqual, ty, &[shift, emitter.pre.c192_i])?
    };
    let subnormal = emitter.u64sel(huge, sign, subnormal)?;
    let finite = emitter.u64sel(is_normal, normal_value, subnormal)?;
    let finite = emitter.u64sel(too_big, infinity, finite)?;
    let high_middle = emitter.u64or(value.0, value.1)?;
    let both = emitter.u64or(high_middle, value.2)?;
    let zero_value = emitter.eq64(both, emitter.pre.zero64)?;
    emitter.u64sel(zero_value, sign, finite)
}
