//! The sources, modifiers and compares of the 16-bit float operations (`half_ops.rs`).

use crate::constants::{FIELD_MODIFIERS, SIGN_BIT};
use crate::model::{
    BinaryOp as Op, Control, Domain, Error, Instruction, Operand, UnaryOp, ValueId,
};
use crate::translate::Translator;

const HALF_ABSOLUTE: u32 = 0x7fff;
const HALF_SIGN: u32 = 0x8000;
/// A gfx10 f16 compare's number: outcomes 0-7 at 0xc8, 8-15 at 0xe8, `v_cmpx` 0x10 above.
const COMPARE_HIGH_GROUP: u16 = 0x20;
const COMPARE_LOW_OUTCOMES: u16 = 7;
const COMPARE_EXEC: u16 = 0x10;
const COMPARE_UNORDERED: u8 = 8;
const OUTPUT_SCALE: [f32; 3] = [2.0, 4.0, 0.5];

/// The modifiers an instruction runs with, and whether its result keeps the other half.
#[derive(Clone, Copy)]
pub(super) struct Modifiers {
    absolute: u8,
    negate: u8,
    clamp: bool,
    output: u8,
    pub halves: u8,
    pub keeps_other_half: bool,
}

/// From `Control::Half`, or from the SDWA form's `Control::Modifiers` or `Control::None`.
pub(super) fn modifiers(control: Control) -> Option<Modifiers> {
    let sdwa = |absolute, negate, clamp, output| Modifiers {
        absolute,
        negate,
        clamp,
        output,
        halves: 0,
        keeps_other_half: false,
    };
    Some(match control {
        Control::Half(half) => Modifiers {
            absolute: half.absolute,
            negate: half.negate,
            clamp: half.clamp,
            output: half.output,
            halves: half.halves,
            keeps_other_half: true,
        },
        Control::Modifiers {
            absolute,
            negate,
            clamp,
            output,
        } => sdwa(absolute, negate, clamp, output),
        Control::None => sdwa(0, 0, false, 0),
        _ => return None,
    })
}

pub(super) fn bit(field: u8, index: usize) -> bool {
    field >> index & 1 != 0
}

impl Translator<'_> {
    /// Source `index`'s 16 bits with its modifiers applied to the sign.
    pub(super) fn half_source(
        &mut self,
        instruction: &Instruction,
        mods: Modifiers,
        index: usize,
    ) -> Result<ValueId, Error> {
        let mut bits = self.source_half(instruction, index, bit(mods.halves, index))?;
        if bit(mods.absolute, index) {
            bits = self.with(Op::And, bits, HALF_ABSOLUTE)?;
        }
        if bit(mods.negate, index) {
            bits = self.with(Op::Xor, bits, HALF_SIGN)?;
        }
        Ok(bits)
    }

    /// A 32-bit float source (`v_cvt_f16_f32`) with its modifiers.
    pub(super) fn float_source(
        &mut self,
        instruction: &Instruction,
        mods: Modifiers,
        index: usize,
    ) -> Result<ValueId, Error> {
        let mut value = self.read(instruction, instruction.sources[index])?;
        if bit(mods.absolute, index) {
            value = self.with(Op::And, value, !SIGN_BIT)?;
        }
        if bit(mods.negate, index) {
            value = self.with(Op::Xor, value, SIGN_BIT)?;
        }
        Ok(value)
    }

    /// The clamp; an output scale only on a 32-bit result (on a 16-bit one nothing here says
    /// whether it scales before or after the rounding).
    pub(super) fn half_result_modifiers(
        &mut self,
        instruction: &Instruction,
        mods: Modifiers,
        mut value: ValueId,
        half: bool,
    ) -> Result<ValueId, Error> {
        if let Some(scale) = usize::from(mods.output)
            .checked_sub(1)
            .and_then(|index| OUTPUT_SCALE.get(index))
        {
            if half {
                let reason = "an output scale on a 16-bit result has no rule";
                return Err(self.error(instruction, FIELD_MODIFIERS, reason));
            }
            value = self.with(Op::FloatMultiply, value, scale.to_bits())?;
        }
        if mods.clamp {
            value = self.unary(UnaryOp::Saturate, value)?;
        }
        Ok(value)
    }

    /// `v_cmp_*_f16` and `v_cmpx_*_f16`, numbered as gfx7's float compares within their group.
    pub(super) fn half_compare(
        &mut self,
        instruction: &Instruction,
        number: u16,
        mods: Modifiers,
    ) -> Result<(), Error> {
        let mut outcomes = (number & COMPARE_LOW_OUTCOMES) as u8;
        if number & COMPARE_HIGH_GROUP != 0 {
            outcomes |= COMPARE_UNORDERED;
        }
        let a = self.half_source(instruction, mods, 0)?;
        let b = self.half_source(instruction, mods, 1)?;
        let a = self.unary(UnaryOp::HalfToFloat, a)?;
        let b = self.unary(UnaryOp::HalfToFloat, b)?;
        let outcome = self.compare_values(Domain::Float, outcomes, a, b)?;
        let lane = self.exec(instruction)?;
        let result = self.and(lane, outcome)?;
        match number & COMPARE_EXEC != 0 {
            true => self.write_mask(instruction, Operand::ExecLo, result),
            false => self.write_mask(instruction, instruction.destination, result),
        }
    }
}
