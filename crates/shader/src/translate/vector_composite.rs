//! Vector opcodes built from several IR operations.

use super::Translator;
use crate::constants::opcodes::vop;
use crate::model::{BinaryOp, Error, Instruction, TernaryOp, UnaryOp, ValueId, ValueKind};

#[path = "vector_integer.rs"]
mod integer;

const INTEGER: [u16; 22] = [
    vop::V_CVT_PKRTZ_F16_F32,
    vop::V_CVT_PKNORM_U16_F32,
    vop::V_CVT_PKNORM_I16_F32,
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
    pub(super) fn op(
        &mut self,
        op: BinaryOp,
        left: ValueId,
        right: ValueId,
    ) -> Result<ValueId, Error> {
        self.binary(op, left, right)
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

    /// Fetches only the sources an opcode reads.
    pub(super) fn composite(&mut self, instruction: &Instruction) -> Result<ValueId, Error> {
        let opcode = instruction.opcode;
        let float = FLOAT.contains(&opcode);
        let used = match opcode {
            vop::V_RSQ_CLAMP_F32 | vop::V_CVT_OFF_F32_I4 => 1,
            vop::V_MUL_I32_I24
            | vop::V_MUL_U32_U24
            | vop::V_BCNT_U32_B32
            | vop::V_CVT_PKRTZ_F16_F32
            | vop::V_CVT_PKNORM_U16_F32
            | vop::V_CVT_PKNORM_I16_F32 => 2,
            byte if (vop::V_CVT_F32_UBYTE0..=vop::V_CVT_F32_UBYTE3).contains(&byte) => 1,
            _ => 3,
        };
        // Two floats become one packed word.
        let float_sources = float
            || matches!(
                opcode,
                vop::V_CVT_PKRTZ_F16_F32 | vop::V_CVT_PKNORM_U16_F32 | vop::V_CVT_PKNORM_I16_F32
            );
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
