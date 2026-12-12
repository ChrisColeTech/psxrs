//! `v_mad_u64_u32` (Sea Islands VOP3b): the 64-bit `S0.u32 * S1.u32 + S2.u64` into a VGPR pair,
//! with the carry out of bit 63 written per lane to the SGPR-pair destination. The encoding has
//! no clamp bit on gfx7 (its bits hold the carry destination), so no clamp applies.

use super::Translator;
use crate::constants::opcodes::vop;
use crate::constants::{COMPARE_LESS, FIELD_MODIFIERS, FIELD_OPCODE, FIELD_OPERAND, SIGN_BIT};
use crate::model::{BinaryOp, Control, Domain, DoubleOp, Error, Instruction, Operand};
use crate::model::{ValueId, ValueKind};

/// Inline integer constants (-16..=64) are the only constants a VOP3 64-bit operand can take
/// here; they are sign-extended to 64 bits.
const INLINE_LEAST: i32 = -16;
const INLINE_MOST: i32 = 64;

pub(super) fn has_translation(opcode: u16) -> bool {
    opcode == vop::V_MAD_U64_U32
}

/// The binary64 operation a `v_*_f64` opcode is (`ValueKind::Double`, on a device with
/// `shaderFloat64` only).
pub(super) fn double(opcode: u16) -> Option<DoubleOp> {
    Some(match opcode {
        vop::V_ADD_F64 => DoubleOp::Add,
        vop::V_MUL_F64 => DoubleOp::Multiply,
        vop::V_FMA_F64 => DoubleOp::FusedMultiplyAdd,
        vop::V_RCP_F64 => DoubleOp::Reciprocal,
        vop::V_CVT_F64_I32 => DoubleOp::FromSigned,
        vop::V_CVT_F64_U32 => DoubleOp::FromUnsigned,
        vop::V_CVT_F64_F32 => DoubleOp::FromFloat,
        vop::V_CVT_F32_F64 => DoubleOp::ToFloat,
        _ => return None,
    })
}

/// The register after `operand` in a pair, or `None` when it has none.
fn high_half(operand: Operand) -> Option<Operand> {
    match operand {
        Operand::Vgpr(index) => index.checked_add(1).map(Operand::Vgpr),
        Operand::Sgpr(index) => index.checked_add(1).map(Operand::Sgpr),
        Operand::VccLo => Some(Operand::VccHi),
        Operand::ExecLo => Some(Operand::ExecHi),
        _ => None,
    }
}

impl Translator<'_> {
    /// A 64-bit source as its (low, high) words.
    pub(super) fn source_pair(
        &mut self,
        instruction: &Instruction,
        index: usize,
    ) -> Result<[ValueId; 2], Error> {
        let operand = instruction.sources[index];
        if let Operand::Constant(word) = operand {
            let value = word.cast_signed();
            if !(INLINE_LEAST..=INLINE_MOST).contains(&value) {
                let reason = "a 64-bit source that is not an inline integer";
                return Err(self.error(instruction, FIELD_OPERAND, reason));
            }
            let high = if value < 0 { u32::MAX } else { 0 };
            return Ok([self.constant(word)?, self.constant(high)?]);
        }
        let Some(high) = high_half(operand) else {
            let reason = format!("{operand:?} as a 64-bit source");
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let low = self.source(instruction, index, false)?;
        Ok([low, self.read(instruction, high)?])
    }

    /// A 64-bit vector instruction: `v_mad_u64_u32`, or a binary64 one.
    pub(super) fn wide(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Some(op) = double(instruction.opcode) else {
            return self.wide_multiply_add(instruction);
        };
        if !self.binary.registers.doubles {
            let reason = "no binary64 on this device (shaderFloat64)";
            return Err(self.error(instruction, FIELD_OPCODE, reason));
        }
        let mut words = Vec::with_capacity(op.words());
        if op.takes_pairs() {
            for index in 0..op.words() / 2 {
                let [low, mut high] = self.source_pair(instruction, index)?;
                high = self.pair_modified(instruction, index, high)?;
                words.extend([low, high]);
            }
        } else {
            let float = op == DoubleOp::FromFloat;
            words.push(self.source(instruction, 0, float)?);
        }
        let first = words[0];
        let mut operands = [first; 6];
        operands[..words.len()].copy_from_slice(&words);
        if !op.gives_pair() {
            let result = self.word(ValueKind::Double(op, operands, false))?;
            let result = self.modified(instruction, true, result)?;
            return self.write(instruction, instruction.destination, result);
        }
        if let Control::Modifiers { clamp, output, .. } = instruction.control
            && (clamp || output != 0)
        {
            let reason = "clamp or output modifier on a binary64 result";
            return Err(self.error(instruction, FIELD_MODIFIERS, reason));
        }
        let Some(high_destination) = high_half(instruction.destination) else {
            let reason = format!("{:?} as a 64-bit destination", instruction.destination);
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let [low, high] = [false, true].map(|high| ValueKind::Double(op, operands, high));
        let (low, high) = (self.word(low)?, self.word(high)?);
        self.write(instruction, instruction.destination, low)?;
        self.write(instruction, high_destination, high)
    }

    /// A binary64 source's high word with VOP3's absolute-value and then negate bits applied
    /// to its sign.
    fn pair_modified(
        &mut self,
        instruction: &Instruction,
        index: usize,
        mut high: ValueId,
    ) -> Result<ValueId, Error> {
        let Control::Modifiers {
            absolute, negate, ..
        } = instruction.control
        else {
            return Ok(high);
        };
        if absolute & (1 << index) != 0 {
            let mask = self.constant(!SIGN_BIT)?;
            high = self.binary(BinaryOp::And, high, mask)?;
        }
        if negate & (1 << index) != 0 {
            let sign = self.constant(SIGN_BIT)?;
            high = self.binary(BinaryOp::Xor, high, sign)?;
        }
        Ok(high)
    }

    pub(super) fn wide_multiply_add(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Some(high_destination) = high_half(instruction.destination) else {
            let reason = format!("{:?} as a 64-bit destination", instruction.destination);
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let a = self.source(instruction, 0, false)?;
        let b = self.source(instruction, 1, false)?;
        let [low_addend, high_addend] = self.source_pair(instruction, 2)?;
        let product_low = self.binary(BinaryOp::Multiply, a, b)?;
        let product_high = self.binary(BinaryOp::MultiplyHighUnsigned, a, b)?;
        let unsigned = Domain::Unsigned;
        let low = self.binary(BinaryOp::Add, product_low, low_addend)?;
        let carried = self.compare_values(unsigned, COMPARE_LESS, low, product_low)?;
        let partial = self.binary(BinaryOp::Add, product_high, high_addend)?;
        let overflowed = self.compare_values(unsigned, COMPARE_LESS, partial, product_high)?;
        let (one, zero) = (self.constant(1)?, self.constant(0)?);
        let step = self.select(carried, one, zero)?;
        let high = self.binary(BinaryOp::Add, partial, step)?;
        // The product's high word is at most 0xfffffffe, so the two carries never both happen.
        let again = self.compare_values(unsigned, COMPARE_LESS, high, partial)?;
        let carry = self.or(overflowed, again)?;
        let carry = self.masked_outcome(instruction, carry)?;
        self.write(instruction, instruction.destination, low)?;
        self.write(instruction, high_destination, high)?;
        self.write_mask(instruction, instruction.sources[3], carry)
    }
}
