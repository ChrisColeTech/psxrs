//! A 192-bit integer for the fused multiply-add: the 106-bit exact product plus an addend
//! aligned up to 80 bits finer still fit, so the single rounding can read it exactly. This file
//! holds the type, its shifts and the wide select; the arithmetic is `binary64_wide_bits.rs`.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use super::binary64_shift::low6;
use crate::model::Error;

/// `(high, middle, low)`: bits 128..191, 64..127, 0..63.
pub(super) type Wide = (Word, Word, Word);

fn msb(emitter: &mut Emitter<'_>, value: Word) -> Result<Word, Error> {
    let ty = emitter.ty.u32;
    emitter.ext(GLOp::FindUMsb, ty, &[value])
}

/// The index of the highest set bit.
pub(super) fn wide_msb(emitter: &mut Emitter<'_>, (h, m, l): Wide) -> Result<Word, Error> {
    let high = msb(emitter, h)?;
    let middle = msb(emitter, m)?;
    let low = msb(emitter, l)?;
    let sixty_four = emitter.pre.c64_32;
    let hundred_twenty_eight = emitter.pre.c128_32;
    let high_raised = emitter.uop(Op::IAdd, high, hundred_twenty_eight)?;
    let middle_raised = emitter.uop(Op::IAdd, middle, sixty_four)?;
    let high_set = emitter.nonzero64(h)?;
    let middle_set = emitter.nonzero64(m)?;
    let picked = emitter.op(
        Op::Select,
        emitter.ty.u32,
        &[middle_set, middle_raised, low],
    )?;
    let picked = emitter.op(Op::Select, emitter.ty.u32, &[high_set, high_raised, picked])?;
    emitter.i32_of_u32(picked)
}

fn complement(emitter: &mut Emitter<'_>, amount: Word) -> Result<Word, Error> {
    let sixty_four = emitter.pre.c64;
    let amount = low6(emitter, amount)?;
    let difference = emitter.u64sub(sixty_four, amount)?;
    low6(emitter, difference)
}

/// `value << amount`, `amount` 0..191.
pub(super) fn shl(emitter: &mut Emitter<'_>, (h, m, l): Wide, amount: Word) -> Result<Wide, Error> {
    let s = low6(emitter, amount)?;
    let t = complement(emitter, amount)?;
    let high = {
        let up = emitter.u64shift(Op::ShiftLeftLogical, h, s)?;
        let down = emitter.u64shift(Op::ShiftRightLogical, m, t)?;
        emitter.u64or(up, down)?
    };
    let middle_up = {
        let up = emitter.u64shift(Op::ShiftLeftLogical, m, s)?;
        let down = emitter.u64shift(Op::ShiftRightLogical, l, t)?;
        emitter.u64or(up, down)?
    };
    let low_up = emitter.u64shift(Op::ShiftLeftLogical, l, s)?;
    let s64 = emitter.eq64(amount, emitter.pre.c64)?;
    let s128 = emitter.eq64(amount, emitter.pre.c128)?;
    let above64 = {
        let over = emitter.u64sub(amount, emitter.pre.c64)?;
        let rest = low6(emitter, over)?;
        let rest_complement = complement(emitter, over)?;
        let high = {
            let up = emitter.u64shift(Op::ShiftLeftLogical, m, rest)?;
            let down = emitter.u64shift(Op::ShiftRightLogical, l, rest_complement)?;
            emitter.u64or(up, down)?
        };
        let middle = emitter.u64shift(Op::ShiftLeftLogical, l, rest)?;
        (high, middle, emitter.pre.zero64)
    };
    let above128 = {
        let over = emitter.u64sub(amount, emitter.pre.c128)?;
        let rest = low6(emitter, over)?;
        let high = emitter.u64shift(Op::ShiftLeftLogical, l, rest)?;
        (high, emitter.pre.zero64, emitter.pre.zero64)
    };
    let over = emitter.uge64(amount, emitter.pre.c192)?;
    let z = (emitter.pre.zero64, emitter.pre.zero64, emitter.pre.zero64);
    let small = (high, middle_up, low_up);
    let mut picked = pick(emitter, s64, above64, small)?;
    picked = pick(emitter, s128, above128, picked)?;
    let huge = pick(emitter, over, z, picked)?;
    let is_zero = emitter.eq64(amount, emitter.pre.zero64)?;
    let original = (h, m, l);
    pick(emitter, is_zero, original, huge)
}

pub(super) fn pick(
    emitter: &mut Emitter<'_>,
    pick: Word,
    yes: Wide,
    no: Wide,
) -> Result<Wide, Error> {
    Ok((
        emitter.u64sel(pick, yes.0, no.0)?,
        emitter.u64sel(pick, yes.1, no.1)?,
        emitter.u64sel(pick, yes.2, no.2)?,
    ))
}

/// `value >> amount` and whether any dropped bit is set, `amount` 0..191 and beyond.
pub(super) fn shr(
    emitter: &mut Emitter<'_>,
    (h, m, l): Wide,
    amount: Word,
) -> Result<(Wide, Word), Error> {
    let s = low6(emitter, amount)?;
    let t = complement(emitter, amount)?;
    let one = emitter.pre.one64;
    let small = (
        emitter.u64shift(Op::ShiftRightLogical, h, s)?,
        {
            let down = emitter.u64shift(Op::ShiftRightLogical, m, s)?;
            let up = emitter.u64shift(Op::ShiftLeftLogical, h, t)?;
            emitter.u64or(down, up)?
        },
        {
            let down = emitter.u64shift(Op::ShiftRightLogical, l, s)?;
            let up = emitter.u64shift(Op::ShiftLeftLogical, m, t)?;
            emitter.u64or(down, up)?
        },
    );
    let small_lost = {
        let raised = emitter.u64shift(Op::ShiftLeftLogical, one, s)?;
        let mask = emitter.u64sub(raised, one)?;
        let masked = emitter.u64and(l, mask)?;
        emitter.nonzero64(masked)?
    };
    let at64 = (emitter.pre.zero64, h, m);
    let at64_lost = emitter.nonzero64(l)?;
    let over64 = emitter.u64sub(amount, emitter.pre.c64)?;
    let rest = low6(emitter, over64)?;
    let rest_complement = complement(emitter, over64)?;
    let middle = (
        emitter.pre.zero64,
        emitter.u64shift(Op::ShiftRightLogical, h, rest)?,
        {
            let down = emitter.u64shift(Op::ShiftRightLogical, m, rest)?;
            let up = emitter.u64shift(Op::ShiftLeftLogical, h, rest_complement)?;
            emitter.u64or(down, up)?
        },
    );
    let middle_lost = {
        let raised = emitter.u64shift(Op::ShiftLeftLogical, one, rest)?;
        let mask = emitter.u64sub(raised, one)?;
        let masked = emitter.u64and(m, mask)?;
        let lower = emitter.nonzero64(l)?;
        let upper = emitter.nonzero64(masked)?;
        emitter.bool_or(lower, upper)?
    };
    let at128 = (emitter.pre.zero64, emitter.pre.zero64, h);
    let lower_bits = emitter.u64or(l, m)?;
    let at128_lost = emitter.nonzero64(lower_bits)?;
    let over128 = emitter.u64sub(amount, emitter.pre.c128)?;
    let rest = low6(emitter, over128)?;
    let upper = (
        emitter.pre.zero64,
        emitter.pre.zero64,
        emitter.u64shift(Op::ShiftRightLogical, h, rest)?,
    );
    let upper_lost = {
        let raised = emitter.u64shift(Op::ShiftLeftLogical, one, rest)?;
        let mask = emitter.u64sub(raised, one)?;
        let masked = emitter.u64and(h, mask)?;
        let lower_bits = emitter.u64or(l, m)?;
        let lower = emitter.nonzero64(lower_bits)?;
        let upper = emitter.nonzero64(masked)?;
        emitter.bool_or(lower, upper)?
    };
    let far = (emitter.pre.zero64, emitter.pre.zero64, emitter.pre.zero64);
    let low_middle = emitter.u64or(h, m)?;
    let all_bits = emitter.u64or(low_middle, l)?;
    let far_lost = emitter.nonzero64(all_bits)?;
    let lt64 = emitter.ult64(amount, emitter.pre.c64)?;
    let at = emitter.eq64(amount, emitter.pre.c64)?;
    let lt128 = emitter.ult64(amount, emitter.pre.c128)?;
    let gt128 = emitter.ugt64(amount, emitter.pre.c128)?;
    let lt192 = emitter.ult64(amount, emitter.pre.c192)?;
    let mut value = pick(emitter, lt64, small, middle)?;
    let mut lost = emitter.bool_sel(lt64, small_lost, middle_lost)?;
    value = pick(emitter, at, at64, value)?;
    lost = emitter.bool_sel(at, at64_lost, lost)?;
    value = pick(emitter, lt128, value, at128)?;
    lost = emitter.bool_sel(lt128, lost, at128_lost)?;
    value = pick(emitter, gt128, upper, value)?;
    lost = emitter.bool_sel(gt128, upper_lost, lost)?;
    value = pick(emitter, lt192, value, far)?;
    lost = emitter.bool_sel(lt192, lost, far_lost)?;
    let zero = emitter.eq64(amount, emitter.pre.zero64)?;
    let value = pick(emitter, zero, (h, m, l), value)?;
    let lost = emitter.bool_sel(zero, emitter.pre.false_bool, lost)?;
    Ok((value, lost))
}
