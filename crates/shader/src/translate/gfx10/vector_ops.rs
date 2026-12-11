//! gfx10 vector operations gfx7 has no rule for: integer minimum, maximum and median of three,
//! bit fields, bit searches, aligns and lane counts, as the ISA text defines them.

use super::{COMPARE_EQUAL, COMPARE_GREATER};
use crate::constants::gfx10_opcodes::{vop1, vop3};
use crate::constants::{COMPARE_LESS, SHIFT_MASK};
use crate::model::{
    BinaryOp as Op, Domain, Error, Instruction, ShaderStage, UnaryOp, ValueId, ValueKind,
};
use crate::translate::Translator;

const SIGN_SHIFT: u32 = 31;
const BYTE_BITS: u32 = 8;
const BYTE_MASK: u32 = 3;

/// Whether this file has the operation's rule.
pub(super) fn integer(operation: (&str, u16)) -> bool {
    matches!(
        operation,
        (
            "vop1",
            vop1::V_FFBH_U32 | vop1::V_FFBL_B32 | vop1::V_FFBH_I32
        ) | (
            "vop3",
            vop3::V_BFE_I32
                | vop3::V_ALIGNBIT_B32
                | vop3::V_ALIGNBYTE_B32
                | vop3::V_MIN3_I32
                | vop3::V_MIN3_U32
                | vop3::V_MAX3_I32
                | vop3::V_MAX3_U32
                | vop3::V_MED3_I32
                | vop3::V_MED3_U32
                | vop3::V_BFM_B32
                | vop3::V_MBCNT_LO_U32_B32
                | vop3::V_MBCNT_HI_U32_B32
        )
    )
}

impl Translator<'_> {
    pub(super) fn gfx10_integer(
        &mut self,
        instruction: &Instruction,
        operation: (&str, u16),
    ) -> Result<(), Error> {
        let count = if operation.0 == "vop1" { 1 } else { 3 };
        let count = match operation.1 {
            vop3::V_BFM_B32 | vop3::V_MBCNT_LO_U32_B32 | vop3::V_MBCNT_HI_U32_B32 => 2,
            _ => count,
        };
        let first = self.source(instruction, 0, false)?;
        let mut sources = [first; 3];
        for (index, source) in sources.iter_mut().enumerate().take(count).skip(1) {
            *source = self.source(instruction, index, false)?;
        }
        let [a, b, c] = sources;
        let result = match operation {
            ("vop1", vop1::V_FFBL_B32) => self.lowest_set(a)?,
            ("vop1", vop1::V_FFBH_U32) => {
                let reversed = self.unary(UnaryOp::BitReverse, a)?;
                self.lowest_set(reversed)?
            }
            // The first bit from the top that differs from the sign bit.
            ("vop1", _) => {
                let sign = self.with(Op::ShiftRightArithmetic, a, SIGN_SHIFT)?;
                let differs = self.binary(Op::Xor, a, sign)?;
                let reversed = self.unary(UnaryOp::BitReverse, differs)?;
                self.lowest_set(reversed)?
            }
            (_, vop3::V_BFE_I32) => self.vector_signed_field(a, b, c)?,
            (_, vop3::V_ALIGNBIT_B32) => {
                let shift = self.with(Op::And, c, SHIFT_MASK)?;
                self.joined(b, a, shift)?
            }
            (_, vop3::V_ALIGNBYTE_B32) => {
                let bytes = self.with(Op::And, c, BYTE_MASK)?;
                let shift = self.with(Op::Multiply, bytes, BYTE_BITS)?;
                self.joined(b, a, shift)?
            }
            (_, vop3::V_MIN3_I32) => self.three(Op::SignedMinimum, [a, b, c])?,
            (_, vop3::V_MIN3_U32) => self.three(Op::UnsignedMinimum, [a, b, c])?,
            (_, vop3::V_MAX3_I32) => self.three(Op::SignedMaximum, [a, b, c])?,
            (_, vop3::V_MAX3_U32) => self.three(Op::UnsignedMaximum, [a, b, c])?,
            (_, vop3::V_MED3_I32) => {
                self.integer_median([Op::SignedMinimum, Op::SignedMaximum], [a, b, c])?
            }
            (_, vop3::V_MED3_U32) => {
                self.integer_median([Op::UnsignedMinimum, Op::UnsignedMaximum], [a, b, c])?
            }
            (_, vop3::V_BFM_B32) => {
                let one = self.constant(1)?;
                let bit = self.binary(Op::ShiftLeft, one, a)?;
                let ones = self.binary(Op::Subtract, bit, one)?;
                self.binary(Op::ShiftLeft, ones, b)?
            }
            (_, number) => {
                let high = number == vop3::V_MBCNT_HI_U32_B32;
                self.lanes_below(instruction, high, a, b)?
            }
        };
        self.write(instruction, instruction.destination, result)
    }

    fn three(&mut self, op: Op, [a, b, c]: [ValueId; 3]) -> Result<ValueId, Error> {
        let partial = self.binary(op, a, b)?;
        self.binary(op, partial, c)
    }

    /// max(min(a, b), min(max(a, b), c)).
    fn integer_median(
        &mut self,
        [low, high]: [Op; 2],
        [a, b, c]: [ValueId; 3],
    ) -> Result<ValueId, Error> {
        let smaller = self.binary(low, a, b)?;
        let larger = self.binary(high, a, b)?;
        let capped = self.binary(low, larger, c)?;
        self.binary(high, smaller, capped)
    }

    /// `v_bfe_i32`: five bits of offset and of width; the field extended by its top bit, and
    /// 0 for a width of 0.
    fn vector_signed_field(
        &mut self,
        value: ValueId,
        offset: ValueId,
        width: ValueId,
    ) -> Result<ValueId, Error> {
        let offset = self.with(Op::And, offset, SHIFT_MASK)?;
        let width = self.with(Op::And, width, SHIFT_MASK)?;
        let moved = self.binary(Op::ShiftRightArithmetic, value, offset)?;
        let thirty_two = self.constant(u32::BITS)?;
        let spare = self.binary(Op::Subtract, thirty_two, width)?;
        let raised = self.binary(Op::ShiftLeft, moved, spare)?;
        let field = self.binary(Op::ShiftRightArithmetic, raised, spare)?;
        let zero = self.constant(0)?;
        let empty = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, width, zero)?;
        self.select(empty, zero, field)
    }

    /// `v_mbcnt_lo/hi_u32_b32`: the set bits of the mask below this lane, in the half `high`
    /// selects, plus the second source. Lane `n` counts lanes `0..n` of a 64-bit mask.
    pub(in crate::translate) fn lanes_below(
        &mut self,
        instruction: &Instruction,
        high: bool,
        mask: ValueId,
        add: ValueId,
    ) -> Result<ValueId, Error> {
        // A `v_mbcnt_*` over a `ds_append` result is the lane's place in the wave, which the
        // module's own atomic already counts (`translate/gds.rs`), so the chain collapses.
        if self.program.appends.contains(&add) {
            return Ok(add);
        }
        // A graphics program's lane is the device subgroup's (`lane_place`): `v_mbcnt_*` over
        // an all-ones mask with nothing added is the lane itself in the low form, and 0 in the
        // high half of a 32-lane subgroup. Keeping it as the lane value lets a draw's private
        // LDS be proven each invocation's own (`translate/draw_shared.rs`).
        if !matches!(self.binary.stage, ShaderStage::Compute | ShaderStage::Mesh) {
            let all_ones = matches!(
                self.program.value(mask)?.kind,
                ValueKind::Constant(u32::MAX)
            );
            let no_add = matches!(self.program.value(add)?.kind, ValueKind::Constant(0));
            if all_ones && no_add {
                return if high {
                    self.constant(0)
                } else {
                    self.lane_place(instruction)
                };
            }
        }
        let place = self.lane_place(instruction)?;
        // The lanes this half covers: 0-31 for the low form, 32-63 for the high one.
        let first = if high { 32 } else { 0 };
        let start = self.constant(first)?;
        let past = self.binary(Op::Subtract, place, start)?;
        let thirty_two = self.constant(u32::BITS)?;
        let zero = self.constant(0)?;
        // Below the half: none; inside it: `past` bits; above it: all 32.
        let below = self.compare_values(Domain::Signed, COMPARE_LESS, past, zero)?;
        let at_least = COMPARE_GREATER | COMPARE_EQUAL;
        let above = self.compare_values(Domain::Signed, at_least, past, thirty_two)?;
        let one = self.constant(1)?;
        let bit = self.binary(Op::ShiftLeft, one, past)?;
        let ones = self.binary(Op::Subtract, bit, one)?;
        let all = self.constant(u32::MAX)?;
        let kept = self.select(above, all, ones)?;
        let kept = self.select(below, zero, kept)?;
        let counted = self.binary(Op::And, mask, kept)?;
        let count = self.unary(UnaryOp::BitCount, counted)?;
        self.binary(Op::Add, count, add)
    }
}
