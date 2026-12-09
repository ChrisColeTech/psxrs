//! Arithmetic and bit tests on the 192-bit value (`binary64_wide.rs`): the fused multiply-add's
//! exact sum and the bits its subnormal rounding reads.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use super::binary64_shift::low6;
use super::binary64_wide::Wide;
use crate::model::Error;

pub(super) fn add(
    emitter: &mut Emitter<'_>,
    (ah, am, al): Wide,
    (bh, bm, bl): Wide,
) -> Result<Wide, Error> {
    let low = emitter.u64add(al, bl)?;
    let carry = emitter.ult64(low, al)?;
    let middle0 = emitter.u64add(am, bm)?;
    let carry0 = emitter.ult64(middle0, am)?;
    let carry_word = emitter.u64sel(carry, emitter.pre.one64, emitter.pre.zero64)?;
    let middle = emitter.u64add(middle0, carry_word)?;
    let carry1 = emitter.ult64(middle, carry_word)?;
    let high = {
        let c0 = emitter.u64sel(carry0, emitter.pre.one64, emitter.pre.zero64)?;
        let c1 = emitter.u64sel(carry1, emitter.pre.one64, emitter.pre.zero64)?;
        let sum = emitter.u64add(ah, bh)?;
        let sum = emitter.u64add(sum, c0)?;
        emitter.u64add(sum, c1)?
    };
    Ok((high, middle, low))
}

pub(super) fn sub(
    emitter: &mut Emitter<'_>,
    (ah, am, al): Wide,
    (bh, bm, bl): Wide,
) -> Result<Wide, Error> {
    let low = emitter.u64sub(al, bl)?;
    let borrow = emitter.ult64(al, bl)?;
    let middle0 = emitter.u64sub(am, bm)?;
    let borrow0 = emitter.ult64(am, bm)?;
    let borrow = emitter.u64sel(borrow, emitter.pre.one64, emitter.pre.zero64)?;
    let middle = emitter.u64sub(middle0, borrow)?;
    let borrow1 = emitter.ult64(middle0, borrow)?;
    let high = {
        let b0 = emitter.u64sel(borrow0, emitter.pre.one64, emitter.pre.zero64)?;
        let b1 = emitter.u64sel(borrow1, emitter.pre.one64, emitter.pre.zero64)?;
        let difference = emitter.u64sub(ah, bh)?;
        let difference = emitter.u64sub(difference, b0)?;
        emitter.u64sub(difference, b1)?
    };
    Ok((high, middle, low))
}

/// Whether `a > b`.
pub(super) fn gt(
    emitter: &mut Emitter<'_>,
    (ah, am, al): Wide,
    (bh, bm, bl): Wide,
) -> Result<Word, Error> {
    let high = emitter.ugt64(ah, bh)?;
    let high_eq = emitter.eq64(ah, bh)?;
    let middle = emitter.ugt64(am, bm)?;
    let middle_eq = emitter.eq64(am, bm)?;
    let low = emitter.ugt64(al, bl)?;
    let middle_part = emitter.bool_and(high_eq, middle)?;
    let low_part = emitter.bool_and(middle_eq, low)?;
    let low_part = emitter.bool_and(high_eq, low_part)?;
    let lower = emitter.bool_or(middle_part, low_part)?;
    emitter.bool_or(high, lower)
}

/// Whether `a >= b`.
pub(super) fn ge(emitter: &mut Emitter<'_>, a: Wide, b: Wide) -> Result<Word, Error> {
    let greater = gt(emitter, a, b)?;
    let high = emitter.eq64(a.0, b.0)?;
    let middle = emitter.eq64(a.1, b.1)?;
    let low = emitter.eq64(a.2, b.2)?;
    let lower = emitter.bool_and(middle, low)?;
    let equal = emitter.bool_and(high, lower)?;
    emitter.bool_or(greater, equal)
}

/// Bit `index` of the wide value, `index` 0..191.
pub(super) fn bit(emitter: &mut Emitter<'_>, (h, m, l): Wide, index: Word) -> Result<Word, Error> {
    let s = low6(emitter, index)?;
    let one = emitter.pre.one64;
    let low = {
        let value = emitter.u64shift(Op::ShiftRightLogical, l, s)?;
        let masked = emitter.u64and(value, one)?;
        emitter.nonzero64(masked)?
    };
    let middle = {
        let value = emitter.u64shift(Op::ShiftRightLogical, m, s)?;
        let masked = emitter.u64and(value, one)?;
        emitter.nonzero64(masked)?
    };
    let high = {
        let value = emitter.u64shift(Op::ShiftRightLogical, h, s)?;
        let masked = emitter.u64and(value, one)?;
        emitter.nonzero64(masked)?
    };
    let lt64 = emitter.ult64(index, emitter.pre.c64)?;
    let lt128 = emitter.ult64(index, emitter.pre.c128)?;
    let picked = emitter.bool_sel(lt64, low, middle)?;
    emitter.bool_sel(lt128, picked, high)
}

/// Whether any bit below `index` is set, `index` 0..192.
pub(super) fn below(
    emitter: &mut Emitter<'_>,
    (h, m, l): Wide,
    index: Word,
) -> Result<Word, Error> {
    let one = emitter.pre.one64;
    let low_bits = {
        let index6 = low6(emitter, index)?;
        let raised = emitter.u64shift(Op::ShiftLeftLogical, one, index6)?;
        let mask = emitter.u64sub(raised, one)?;
        let masked = emitter.u64and(l, mask)?;
        emitter.nonzero64(masked)?
    };
    let over64 = emitter.u64sub(index, emitter.pre.c64)?;
    let rest = low6(emitter, over64)?;
    let middle_bits = {
        let raised = emitter.u64shift(Op::ShiftLeftLogical, one, rest)?;
        let mask = emitter.u64sub(raised, one)?;
        let masked = emitter.u64and(m, mask)?;
        emitter.nonzero64(masked)?
    };
    let over128 = emitter.u64sub(index, emitter.pre.c128)?;
    let rest = low6(emitter, over128)?;
    let high_bits = {
        let raised = emitter.u64shift(Op::ShiftLeftLogical, one, rest)?;
        let mask = emitter.u64sub(raised, one)?;
        let masked = emitter.u64and(h, mask)?;
        emitter.nonzero64(masked)?
    };
    let any_low = emitter.nonzero64(l)?;
    let any_middle = emitter.nonzero64(m)?;
    let low_and_middle = emitter.bool_or(any_low, any_middle)?;
    let low_middle = emitter.u64or(h, m)?;
    let all_bits = emitter.u64or(low_middle, l)?;
    let all = emitter.nonzero64(all_bits)?;
    let lt64 = emitter.ult64(index, emitter.pre.c64)?;
    let at64 = emitter.eq64(index, emitter.pre.c64)?;
    let lt128 = emitter.ult64(index, emitter.pre.c128)?;
    let at128 = emitter.eq64(index, emitter.pre.c128)?;
    let lt192 = emitter.ult64(index, emitter.pre.c192)?;
    let low_or_middle = emitter.bool_or(any_low, middle_bits)?;
    let picked = emitter.bool_sel(lt64, low_bits, low_or_middle)?;
    let picked = emitter.bool_sel(at64, any_low, picked)?;
    let middle_or_high = emitter.bool_or(low_and_middle, high_bits)?;
    let picked = emitter.bool_sel(lt128, picked, middle_or_high)?;
    let picked = emitter.bool_sel(at128, low_and_middle, picked)?;
    let picked = emitter.bool_sel(lt192, picked, all)?;
    let zero_index = emitter.eq64(index, emitter.pre.zero64)?;
    emitter.bool_sel(zero_index, emitter.pre.false_bool, picked)
}
