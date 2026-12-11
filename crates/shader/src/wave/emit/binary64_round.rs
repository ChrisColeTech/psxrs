//! Rounding an exact binary value to the nearest `f64` (binary64), ties to even: the shared
//! last step of add and multiply. The value is a 128-bit integer `(high, low)` times
//! `2^elsb`, and `sticky` says a nonzero fraction below its least significant bit remains.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;

use super::binary64_shift::{below, bit128, shl_low, shr_low, shr_sticky};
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

fn gt32(emitter: &mut Emitter<'_>, a: Word, b: Word) -> Result<Word, Error> {
    let ty = emitter.ty.bool;
    emitter.op(Op::SGreaterThan, ty, &[a, b])
}

/// The index of the highest set bit of `(high, low)`, as a signed word.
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

/// Rounds `(high, low) * 2^elsb` to the nearest `f64`, ties to even, where `sticky` says a
/// nonzero fraction below the 128-bit value remains.
pub(super) fn round128(
    emitter: &mut Emitter<'_>,
    sign: Word,
    high: Word,
    low: Word,
    elsb: Word,
    sticky_in: Word,
) -> Result<Word, Error> {
    let (zero_i, one_i) = (emitter.pre.zero_i, emitter.pre.one_i);
    let p = msb128(emitter, high, low)?;
    let e = add32(emitter, p, elsb)?;
    let both = emitter.u64or(high, low)?;
    let zero_value = emitter.eq64(both, emitter.pre.zero64)?;
    let low_limit = emitter.pre.minus1022_i;
    let high_limit = emitter.pre.c1024_i;
    let is_normal = ge32(emitter, e, low_limit)?;
    let too_big = ge32(emitter, e, high_limit)?;

    // Normal result: the top 53 bits of the exact value plus its guard region.
    let fifty_five = emitter.pre.c55_i;
    let p_ge = ge32(emitter, p, fifty_five)?;
    let down_i = sub32(emitter, p, fifty_five)?;
    let up_i = sub32(emitter, fifty_five, p)?;
    let down = emitter.u64_of_i32(down_i)?;
    let up = emitter.u64_of_i32(up_i)?;
    let down_work = shr_low(emitter, high, low, down)?;
    let down_sticky = shr_sticky(emitter, high, low, down)?;
    let up_work = shl_low(emitter, high, low, up)?;
    let work = emitter.u64sel(p_ge, down_work, up_work)?;
    let no = emitter.pre.false_bool;
    let dropped = emitter.bool_sel(p_ge, down_sticky, no)?;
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
    let guard_bit = emitter.u64and(work, one)?;
    let low_sticky = emitter.nonzero64(guard_bit)?;
    let sticky = emitter.bool_or(dropped, low_sticky)?;
    let odd_bits = emitter.u64and(sig, one)?;
    let odd = emitter.nonzero64(odd_bits)?;
    let tail = emitter.bool_or(round, sticky)?;
    let tail = emitter.bool_or(tail, odd)?;
    let increment = emitter.bool_and(guard, tail)?;
    let amount = emitter.u64sel(increment, one, emitter.pre.zero64)?;
    let sig = emitter.u64add(sig, amount)?;
    let bumped = emitter.uge64(sig, emitter.pre.bit53)?;
    let shifted = emitter.u64shift(Op::ShiftRightLogical, sig, one)?;
    let sig = emitter.u64sel(bumped, shifted, sig)?;
    let bump = emitter.i32sel(bumped, one_i, zero_i)?;
    let e = add32(emitter, e, bump)?;
    let over = ge32(emitter, e, high_limit)?;
    let field = add32(emitter, e, emitter.pre.c1023_i)?;
    let field = emitter.u64_of_i32(field)?;
    let field = emitter.u64shift(Op::ShiftLeftLogical, field, emitter.pre.c52)?;
    let frac = emitter.u64and(sig, emitter.pre.frac)?;
    let magnitude = emitter.u64or(field, frac)?;
    let normal_value = emitter.u64or(sign, magnitude)?;
    let infinity = emitter.u64or(sign, emitter.pre.inf)?;
    let normal_value = emitter.u64sel(over, infinity, normal_value)?;

    // Subnormal or zero result: round at the least significant bit of 2^-1074.
    let two_elsb = emitter.pre.c1074_i;
    let normal_lsb = add32(emitter, elsb, two_elsb)?;
    let shift = sub32(emitter, zero_i, normal_lsb)?;
    let positive = gt32(emitter, shift, zero_i)?;
    let shift_u = emitter.u64_of_i32(shift)?;
    let magnitude = emitter.u64sel(positive, shift_u, emitter.pre.zero64)?;
    let q = {
        let s = super::binary64_shift::low6(emitter, magnitude)?;
        let down = emitter.u64shift(Op::ShiftRightLogical, low, s)?;
        let sixty_four = emitter.pre.c64;
        let complement = emitter.u64sub(sixty_four, s)?;
        let complement = super::binary64_shift::low6(emitter, complement)?;
        let up = emitter.u64shift(Op::ShiftLeftLogical, high, complement)?;
        let inside = emitter.u64or(down, up)?;
        let lt = emitter.ult64(magnitude, sixty_four)?;
        emitter.u64sel(lt, inside, emitter.pre.zero64)?
    };
    let below_one = emitter.u64sub(magnitude, one)?;
    let half = bit128(emitter, high, low, below_one)?;
    let rest = below(emitter, high, low, below_one)?;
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
    let down_value = emitter.u64or(sign, magnitude)?;
    let left_i = sub32(emitter, zero_i, shift)?;
    let left = emitter.u64_of_i32(left_i)?;
    let q = shl_low(emitter, high, low, left)?;
    let carried = emitter.uge64(q, smallest)?;
    let q = emitter.u64sel(carried, emitter.pre.zero64, q)?;
    let exp = emitter.u64sel(carried, smallest, emitter.pre.zero64)?;
    let magnitude = emitter.u64or(exp, q)?;
    let exact = emitter.u64or(sign, magnitude)?;
    let subnormal = emitter.u64sel(positive, down_value, exact)?;
    let huge = ge32(emitter, shift, emitter.pre.c128_i)?;
    let subnormal = emitter.u64sel(huge, sign, subnormal)?;
    let finite = emitter.u64sel(is_normal, normal_value, subnormal)?;
    let infinity = emitter.u64or(sign, emitter.pre.inf)?;
    let finite_or_inf = emitter.u64sel(too_big, infinity, finite)?;
    emitter.u64sel(zero_value, sign, finite_or_inf)
}
