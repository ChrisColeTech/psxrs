//! Shifts of a 128-bit value held as `(high, low)` `u64`s, with the bits a right shift drops
//! reported as a sticky. Shift amounts are `u64` words; SPIR-V's shift of a 64-bit value by 64
//! or more is undefined, so every case is computed with an amount clamped below 64 and selected.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use crate::model::Error;

/// `amount` clamped to 0..63.
pub(super) fn low6(emitter: &mut Emitter<'_>, amount: Word) -> Result<Word, Error> {
    let mask = emitter.pre.c63;
    emitter.u64and(amount, mask)
}

/// `64 - amount`, clamped to 0..63 (0 when `amount` is 0 or a multiple of 64).
fn complement(emitter: &mut Emitter<'_>, amount: Word) -> Result<Word, Error> {
    let sixty_four = emitter.pre.c64;
    let amount = low6(emitter, amount)?;
    let difference = emitter.u64sub(sixty_four, amount)?;
    low6(emitter, difference)
}

/// The low 64 bits of `(high, low) >> amount`, `amount` 0..127.
pub(super) fn shr_low(
    emitter: &mut Emitter<'_>,
    high: Word,
    low: Word,
    amount: Word,
) -> Result<Word, Error> {
    let s = low6(emitter, amount)?;
    let t = complement(emitter, amount)?;
    let down = emitter.u64shift(Op::ShiftRightLogical, low, s)?;
    let up = emitter.u64shift(Op::ShiftLeftLogical, high, t)?;
    let inside = emitter.u64or(down, up)?;
    let sixty_four = emitter.pre.c64;
    let rest = emitter.u64sub(amount, sixty_four)?;
    let rest = low6(emitter, rest)?;
    let above = emitter.u64shift(Op::ShiftRightLogical, high, rest)?;
    let lt64 = emitter.ult64(amount, sixty_four)?;
    let lt128 = emitter.ult64(amount, emitter.pre.c128)?;
    let picked = emitter.u64sel(lt64, inside, above)?;
    let picked = emitter.u64sel(lt128, picked, emitter.pre.zero64)?;
    let zero = emitter.eq64(amount, emitter.pre.zero64)?;
    emitter.u64sel(zero, low, picked)
}

/// Whether any bit `(high, low) >> amount` drops is set, `amount` 0..128 and beyond.
pub(super) fn shr_sticky(
    emitter: &mut Emitter<'_>,
    high: Word,
    low: Word,
    amount: Word,
) -> Result<Word, Error> {
    let s = low6(emitter, amount)?;
    let ones = {
        let one = emitter.pre.one64;
        let shifted = emitter.u64shift(Op::ShiftLeftLogical, one, s)?;
        emitter.u64sub(shifted, one)?
    };
    let masked = emitter.u64and(low, ones)?;
    let inside = emitter.nonzero64(masked)?;
    let at64 = emitter.nonzero64(low)?;
    let sixty_four = emitter.pre.c64;
    let rest = emitter.u64sub(amount, sixty_four)?;
    let rest = low6(emitter, rest)?;
    let ones = {
        let one = emitter.pre.one64;
        let shifted = emitter.u64shift(Op::ShiftLeftLogical, one, rest)?;
        emitter.u64sub(shifted, one)?
    };
    let masked = emitter.u64and(high, ones)?;
    let upper = emitter.nonzero64(masked)?;
    let any_low = emitter.nonzero64(low)?;
    let above = emitter.bool_or(any_low, upper)?;
    let both = emitter.u64or(high, low)?;
    let far = emitter.nonzero64(both)?;
    let lt64 = emitter.ult64(amount, sixty_four)?;
    let at = emitter.eq64(amount, sixty_four)?;
    let lt128 = emitter.ult64(amount, emitter.pre.c128)?;
    let picked = emitter.bool_sel(lt64, inside, above)?;
    let picked = emitter.bool_sel(at, at64, picked)?;
    emitter.bool_sel(lt128, picked, far)
}

/// The low 64 bits of `(high, low) << amount`, `amount` 0..63.
pub(super) fn shl_low(
    emitter: &mut Emitter<'_>,
    high: Word,
    low: Word,
    amount: Word,
) -> Result<Word, Error> {
    let s = low6(emitter, amount)?;
    let t = complement(emitter, amount)?;
    let up = emitter.u64shift(Op::ShiftLeftLogical, low, s)?;
    let down = emitter.u64shift(Op::ShiftRightLogical, high, t)?;
    let inside = emitter.u64or(up, down)?;
    let zero = emitter.eq64(amount, emitter.pre.zero64)?;
    let lt64 = emitter.ult64(amount, emitter.pre.c64)?;
    let picked = emitter.u64sel(lt64, inside, emitter.pre.zero64)?;
    emitter.u64sel(zero, low, picked)
}

/// Bit `index` of `(high, low)`, `index` 0..127.
pub(super) fn bit128(
    emitter: &mut Emitter<'_>,
    high: Word,
    low: Word,
    index: Word,
) -> Result<Word, Error> {
    let s = low6(emitter, index)?;
    let low_bit = emitter.u64shift(Op::ShiftRightLogical, low, s)?;
    let low_set = {
        let one = emitter.pre.one64;
        let masked = emitter.u64and(low_bit, one)?;
        emitter.nonzero64(masked)?
    };
    let sixty_four = emitter.pre.c64;
    let rest = emitter.u64sub(index, sixty_four)?;
    let rest = low6(emitter, rest)?;
    let high_bit = emitter.u64shift(Op::ShiftRightLogical, high, rest)?;
    let high_set = {
        let one = emitter.pre.one64;
        let masked = emitter.u64and(high_bit, one)?;
        emitter.nonzero64(masked)?
    };
    let lt64 = emitter.ult64(index, sixty_four)?;
    emitter.bool_sel(lt64, low_set, high_set)
}

/// Whether any bit below `index` of `(high, low)` is set, `index` 0..128.
pub(super) fn below(
    emitter: &mut Emitter<'_>,
    high: Word,
    low: Word,
    index: Word,
) -> Result<Word, Error> {
    let zero_index = emitter.eq64(index, emitter.pre.zero64)?;
    let sixty_four = emitter.pre.c64;
    let s = low6(emitter, index)?;
    let ones = {
        let one = emitter.pre.one64;
        let shifted = emitter.u64shift(Op::ShiftLeftLogical, one, s)?;
        emitter.u64sub(shifted, one)?
    };
    let at64 = emitter.eq64(index, sixty_four)?;
    let low_ones = emitter.u64sel(at64, emitter.pre.max64, ones)?;
    let masked = emitter.u64and(low, low_ones)?;
    let in_low = emitter.nonzero64(masked)?;
    let rest = emitter.u64sub(index, sixty_four)?;
    let rest = low6(emitter, rest)?;
    let ones = {
        let one = emitter.pre.one64;
        let shifted = emitter.u64shift(Op::ShiftLeftLogical, one, rest)?;
        emitter.u64sub(shifted, one)?
    };
    let masked = emitter.u64and(high, ones)?;
    let upper = emitter.nonzero64(masked)?;
    let any_low = emitter.nonzero64(low)?;
    let above = emitter.bool_or(any_low, upper)?;
    let both = emitter.u64or(high, low)?;
    let far = emitter.nonzero64(both)?;
    let lt64 = emitter.ult64(index, sixty_four)?;
    let lt128 = emitter.ult64(index, emitter.pre.c128)?;
    let picked = emitter.bool_sel(lt64, in_low, above)?;
    let picked = emitter.bool_sel(lt128, picked, far)?;
    emitter.bool_sel(zero_index, emitter.pre.false_bool, picked)
}
