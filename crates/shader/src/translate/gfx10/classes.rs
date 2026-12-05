//! `v_cmp_class_f32` and `v_cmpx_class_f32`, from the float's bits as the ISA text has them.

use super::COMPARE_EQUAL;
use crate::constants::COMPARE_NOT_EQUAL;
use crate::model::{BinaryOp as Op, Domain, Error, Instruction, Operand};
use crate::translate::Translator;

const MANTISSA: u32 = 0x007f_ffff;
const EXPONENT_SHIFT: u32 = 23;
const EXPONENT_MAX: u32 = 0xff;
const QUIET_SHIFT: u32 = 22;
const SIGN_SHIFT: u32 = 31;
/// The class bits: 0 signalling NaN, 1 quiet NaN, then 2 to 5 negative infinity, normal,
/// denormal and zero, and 6 to 9 the positive ones in the other order. These are the
/// positive ones of infinity, normal, denormal and zero; a negative one is 11 minus it.
const POSITIVE: [u32; 4] = [9, 8, 7, 6];
const NEGATIVE_FROM: u32 = 11;

impl Translator<'_> {
    /// Whether the bit of the second source that names the first one's class is set. The
    /// first source's own bits are read, so a denormal is a denormal in any float mode.
    pub(super) fn class_compare(
        &mut self,
        instruction: &Instruction,
        exec_only: bool,
    ) -> Result<(), Error> {
        let x = self.source(instruction, 0, true)?;
        let classes = self.source(instruction, 1, false)?;
        let exponent = self.with(Op::ShiftRightLogical, x, EXPONENT_SHIFT)?;
        let exponent = self.with(Op::And, exponent, EXPONENT_MAX)?;
        let mantissa = self.with(Op::And, x, MANTISSA)?;
        let zero = self.constant(0)?;
        let top = self.constant(EXPONENT_MAX)?;
        let equal =
            |this: &mut Self, a, b| this.compare_values(Domain::Unsigned, COMPARE_EQUAL, a, b);
        let special = equal(self, exponent, top)?;
        let small = equal(self, exponent, zero)?;
        let empty = equal(self, mantissa, zero)?;
        let [infinity, normal, denormal, nothing] = POSITIVE;
        let (infinity, normal) = (self.constant(infinity)?, self.constant(normal)?);
        let (denormal, nothing) = (self.constant(denormal)?, self.constant(nothing)?);
        let small_kind = self.select(empty, nothing, denormal)?;
        let finite = self.select(small, small_kind, normal)?;
        let positive = self.select(special, infinity, finite)?;
        let sign = self.with(Op::ShiftRightLogical, x, SIGN_SHIFT)?;
        let unsigned = Domain::Unsigned;
        let negative_side = self.compare_values(unsigned, COMPARE_NOT_EQUAL, sign, zero)?;
        let mirrored = self.constant(NEGATIVE_FROM)?;
        let negative = self.binary(Op::Subtract, mirrored, positive)?;
        let signed = self.select(negative_side, negative, positive)?;
        let quiet = self.with(Op::ShiftRightLogical, x, QUIET_SHIFT)?;
        let quiet = self.with(Op::And, quiet, 1)?;
        let full = self.not(empty)?;
        let nan = self.and(special, full)?;
        let index = self.select(nan, quiet, signed)?;
        let shifted = self.binary(Op::ShiftRightLogical, classes, index)?;
        let bit = self.with(Op::And, shifted, 1)?;
        let outcome = self.compare_values(unsigned, COMPARE_NOT_EQUAL, bit, zero)?;
        let lane = self.exec(instruction)?;
        let result = self.and(lane, outcome)?;
        let target = match exec_only {
            true => Operand::ExecLo,
            false => instruction.destination,
        };
        self.write_mask(instruction, target, result)
    }
}
