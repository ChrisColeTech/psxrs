//! Vector opcodes built from several IR operations.

use super::Translator;
use crate::constants::opcodes::vop;
use crate::model::{BinaryOp, Error, Instruction, TernaryOp, UnaryOp, ValueId, ValueKind};

const INTEGER: [u16; 20] = [
    vop::V_CVT_PKRTZ_F16_F32,
    vop::V_SAD_U32,
    vop::V_BFE_U32,
    vop::V_BFI_B32,
    vop::V_MAD_I32_I24,
    vop::V_MAD_U32_U24,
    vop::V_MUL_I32_I24,
    vop::V_MUL_U32_U24,
    vop::V_BCNT_U32_B32,
    vop::V_CVT_F32_UBYTE0,
    vop::V_CVT_F32_UBYTE1,
    vop::V_CVT_F32_UBYTE2,
    vop::V_CVT_F32_UBYTE3,
    vop::V_CVT_OFF_F32_I4,
    vop::V_MIN3_I32,
    vop::V_MIN3_U32,
    vop::V_MAX3_I32,
    vop::V_MAX3_U32,
    vop::V_MED3_I32,
    vop::V_MED3_U32,
];
const FLOAT: [u16; 5] = [
    vop::V_FMA_F32,
    vop::V_MIN3_F32,
    vop::V_MAX3_F32,
    vop::V_MED3_F32,
    vop::V_RSQ_CLAMP_F32,
];
/// A 24-bit operand sits in the low bits of its word.
const SHIFT_24: u32 = 8;
const MASK_24: u32 = 0x00ff_ffff;
const NIBBLE_SHIFT: u32 = 28;
const SIXTEENTH: f32 = 0.0625;

/// Whether a composite opcode's result is a float (its result modifiers then apply).
pub(super) fn result_is_float(opcode: u16) -> Option<bool> {
    if FLOAT.contains(&opcode) {
        return Some(true);
    }
    let converts = (vop::V_CVT_F32_UBYTE0..=vop::V_CVT_F32_UBYTE3).contains(&opcode)
        || opcode == vop::V_CVT_OFF_F32_I4;
    INTEGER.contains(&opcode).then_some(converts)
}

impl Translator<'_> {
    fn op(&mut self, op: BinaryOp, left: ValueId, right: ValueId) -> Result<ValueId, Error> {
        self.binary(op, left, right)
    }

    /// The low 24 bits of a word, sign- or zero-extended.
    fn extend_24(&mut self, value: ValueId, signed: bool) -> Result<ValueId, Error> {
        if !signed {
            let mask = self.constant(MASK_24)?;
            return self.op(BinaryOp::And, value, mask);
        }
        let shift = self.constant(SHIFT_24)?;
        let high = self.op(BinaryOp::ShiftLeft, value, shift)?;
        self.op(BinaryOp::ShiftRightArithmetic, high, shift)
    }

    fn float_composite(&mut self, opcode: u16, [a, b, c]: [ValueId; 3]) -> Result<ValueId, Error> {
        let (min, max) = (BinaryOp::FloatMinimum, BinaryOp::FloatMaximum);
        match opcode {
            vop::V_FMA_F32 => self.word(ValueKind::Ternary {
                op: TernaryOp::FusedMultiplyAdd,
                operands: [a, b, c],
            }),
            vop::V_MIN3_F32 | vop::V_MAX3_F32 => {
                let op = if opcode == vop::V_MIN3_F32 { min } else { max };
                let first = self.op(op, a, b)?;
                self.op(op, first, c)
            }
            vop::V_MED3_F32 => self.median([a, b, c]),
            // 1/sqrt(x) held inside the finite floats.
            _ => {
                let root = self.unary(UnaryOp::ReciprocalSqrt, a)?;
                let (most, least) = (self.constant(f32::MAX.to_bits())?, f32::MIN.to_bits());
                let least = self.constant(least)?;
                let capped = self.op(min, root, most)?;
                self.op(max, capped, least)
            }
        }
    }

    fn integer_composite(
        &mut self,
        opcode: u16,
        [a, b, c]: [ValueId; 3],
    ) -> Result<ValueId, Error> {
        let one = self.constant(1)?;
        match opcode {
            vop::V_CVT_PKRTZ_F16_F32 => self.packed_halves([a, b]),
            vop::V_SAD_U32 => {
                let high = self.op(BinaryOp::UnsignedMaximum, a, b)?;
                let low = self.op(BinaryOp::UnsignedMinimum, a, b)?;
                let distance = self.op(BinaryOp::Subtract, high, low)?;
                self.op(BinaryOp::Add, distance, c)
            }
            vop::V_MIN3_I32
            | vop::V_MIN3_U32
            | vop::V_MAX3_I32
            | vop::V_MAX3_U32
            | vop::V_MED3_I32
            | vop::V_MED3_U32 => {
                let signed = [vop::V_MIN3_I32, vop::V_MAX3_I32, vop::V_MED3_I32].contains(&opcode);
                let (min, max) = match signed {
                    true => (BinaryOp::SignedMinimum, BinaryOp::SignedMaximum),
                    false => (BinaryOp::UnsignedMinimum, BinaryOp::UnsignedMaximum),
                };
                let low = self.op(min, a, b)?;
                let high = self.op(max, a, b)?;
                match opcode {
                    vop::V_MIN3_I32 | vop::V_MIN3_U32 => self.op(min, low, c),
                    vop::V_MAX3_I32 | vop::V_MAX3_U32 => self.op(max, high, c),
                    _ => {
                        let capped = self.op(min, high, c)?;
                        self.op(max, low, capped)
                    }
                }
            }
            // (a >> b) & ((1 << c) - 1); shifts use the low five bits already.
            vop::V_BFE_U32 => {
                let shifted = self.op(BinaryOp::ShiftRightLogical, a, b)?;
                let bit = self.op(BinaryOp::ShiftLeft, one, c)?;
                let mask = self.op(BinaryOp::Subtract, bit, one)?;
                self.op(BinaryOp::And, shifted, mask)
            }
            vop::V_BFI_B32 => {
                let kept = self.op(BinaryOp::And, a, b)?;
                let inverse = self.unary(UnaryOp::Not, a)?;
                let other = self.op(BinaryOp::And, inverse, c)?;
                self.op(BinaryOp::Or, kept, other)
            }
            vop::V_MAD_I32_I24 | vop::V_MAD_U32_U24 | vop::V_MUL_I32_I24 | vop::V_MUL_U32_U24 => {
                let signed = [vop::V_MAD_I32_I24, vop::V_MUL_I32_I24].contains(&opcode);
                let left = self.extend_24(a, signed)?;
                let right = self.extend_24(b, signed)?;
                let product = self.op(BinaryOp::Multiply, left, right)?;
                if [vop::V_MUL_I32_I24, vop::V_MUL_U32_U24].contains(&opcode) {
                    return Ok(product);
                }
                self.op(BinaryOp::Add, product, c)
            }
            vop::V_BCNT_U32_B32 => {
                let count = self.unary(UnaryOp::BitCount, a)?;
                self.op(BinaryOp::Add, count, b)
            }
            vop::V_CVT_OFF_F32_I4 => {
                let shift = self.constant(NIBBLE_SHIFT)?;
                let high = self.op(BinaryOp::ShiftLeft, a, shift)?;
                let nibble = self.op(BinaryOp::ShiftRightArithmetic, high, shift)?;
                let float = self.unary(UnaryOp::SignedToFloat, nibble)?;
                let scale = self.constant(SIXTEENTH.to_bits())?;
                self.op(BinaryOp::FloatMultiply, float, scale)
            }
            _ => {
                let byte = u32::from(opcode - vop::V_CVT_F32_UBYTE0);
                let shift = self.constant(byte * u8::BITS)?;
                let mask = self.constant(u32::from(u8::MAX))?;
                let shifted = self.op(BinaryOp::ShiftRightLogical, a, shift)?;
                let masked = self.op(BinaryOp::And, shifted, mask)?;
                self.unary(UnaryOp::UnsignedToFloat, masked)
            }
        }
    }

    /// Fetches only the sources an opcode reads.
    pub(super) fn composite(&mut self, instruction: &Instruction) -> Result<ValueId, Error> {
        let opcode = instruction.opcode;
        let float = FLOAT.contains(&opcode);
        let used = match opcode {
            vop::V_RSQ_CLAMP_F32 | vop::V_CVT_OFF_F32_I4 => 1,
            vop::V_MUL_I32_I24
            | vop::V_MUL_U32_U24
            | vop::V_BCNT_U32_B32
            | vop::V_CVT_PKRTZ_F16_F32 => 2,
            byte if (vop::V_CVT_F32_UBYTE0..=vop::V_CVT_F32_UBYTE3).contains(&byte) => 1,
            _ => 3,
        };
        // Two floats become one packed word.
        let float_sources = float || opcode == vop::V_CVT_PKRTZ_F16_F32;
        let first = self.source(instruction, 0, float_sources)?;
        let mut operands = [first; 3];
        for (index, operand) in operands.iter_mut().enumerate().take(used).skip(1) {
            *operand = self.source(instruction, index, float_sources)?;
        }
        if float {
            self.float_composite(opcode, operands)
        } else {
            self.integer_composite(opcode, operands)
        }
    }
}
