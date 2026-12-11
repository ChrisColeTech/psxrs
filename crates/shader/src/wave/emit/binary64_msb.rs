//! The index of a 64-bit word's highest set bit, from its two halves: `FindUMsb` takes 32-bit
//! operands only (GLSL.std.450; `spirv-val` refuses a wider one, and a driver's compiler may
//! die on it).

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use crate::model::Error;

/// The highest set bit of the `u64` `value`, as an unsigned word: 0 to 63, or all ones when
/// `value` is 0 (what `FindUMsb` gives for 0).
pub(super) fn msb64(emitter: &mut Emitter<'_>, value: Word) -> Result<Word, Error> {
    let u32_ty = emitter.ty.u32;
    let low = emitter.u32_of_u64(value)?;
    let c32 = emitter.pre.c32;
    let shifted = emitter.u64op(Op::ShiftRightLogical, &[value, c32])?;
    let high = emitter.u32_of_u64(shifted)?;
    let low_msb = emitter.ext(GLOp::FindUMsb, u32_ty, &[low])?;
    let high_msb = emitter.ext(GLOp::FindUMsb, u32_ty, &[high])?;
    let thirty_two = emitter.constant(u32_ty, 32);
    let raised = emitter.uop(Op::IAdd, high_msb, thirty_two)?;
    let zero = emitter.pre.zero32;
    let high_set = emitter.test(Op::INotEqual, high, zero)?;
    emitter.select(high_set, raised, low_msb)
}
