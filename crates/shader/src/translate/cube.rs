//! `v_cube*_f32`: which face of a cube map a direction (x, y, z) points at, and where on it.
//! The major axis is z when |z| is at least |x| and |y|, else y when |y| is at least |x|,
//! else x. A program divides the face coordinates by the doubled major axis itself and then
//! samples the face as a layer.

use super::Translator;
use crate::constants::SIGN_BIT;
use crate::constants::opcodes::vop;
use crate::model::{BinaryOp, Domain, Error, Instruction, ValueId};

/// Compare outcome masks: bit 0 less, bit 1 equal, bit 2 greater.
const LESS: u8 = 0b001;
const AT_LEAST: u8 = 0b110;
/// The faces in the order +x, -x, +y, -y, +z, -z.
const FACES: [f32; 6] = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
const DOUBLE: f32 = 2.0;

pub(super) fn has_translation(opcode: u16) -> bool {
    (vop::V_CUBEID_F32..=vop::V_CUBEMA_F32).contains(&opcode)
}

impl Translator<'_> {
    fn float_constant(&mut self, value: f32) -> Result<ValueId, Error> {
        self.constant(value.to_bits())
    }

    fn negated(&mut self, value: ValueId) -> Result<ValueId, Error> {
        let sign = self.constant(SIGN_BIT)?;
        self.binary(BinaryOp::Xor, value, sign)
    }

    /// `value < 0 ? if_negative : otherwise`.
    fn by_sign(
        &mut self,
        value: ValueId,
        if_negative: ValueId,
        otherwise: ValueId,
    ) -> Result<ValueId, Error> {
        let zero = self.float_constant(0.0)?;
        let negative = self.compare_values(Domain::Float, LESS, value, zero)?;
        self.select(negative, if_negative, otherwise)
    }

    /// The result of one cube instruction, before the result modifiers.
    pub(super) fn cube(&mut self, instruction: &Instruction) -> Result<ValueId, Error> {
        let x = self.source(instruction, 0, true)?;
        let y = self.source(instruction, 1, true)?;
        let z = self.source(instruction, 2, true)?;
        let mask = self.constant(!SIGN_BIT)?;
        let size_x = self.binary(BinaryOp::And, x, mask)?;
        let size_y = self.binary(BinaryOp::And, y, mask)?;
        let size_z = self.binary(BinaryOp::And, z, mask)?;
        let z_over_x = self.compare_values(Domain::Float, AT_LEAST, size_z, size_x)?;
        let z_over_y = self.compare_values(Domain::Float, AT_LEAST, size_z, size_y)?;
        let z_major = self.and(z_over_x, z_over_y)?;
        let y_major = self.compare_values(Domain::Float, AT_LEAST, size_y, size_x)?;
        // What the instruction gives on an x, y and z face.
        let [on_x, on_y, on_z] = match instruction.opcode {
            vop::V_CUBEID_F32 => {
                let mut faces = [x; 6];
                for (slot, face) in faces.iter_mut().zip(FACES) {
                    *slot = self.float_constant(face)?;
                }
                [
                    self.by_sign(x, faces[1], faces[0])?,
                    self.by_sign(y, faces[3], faces[2])?,
                    self.by_sign(z, faces[5], faces[4])?,
                ]
            }
            vop::V_CUBESC_F32 => {
                let (minus_x, minus_z) = (self.negated(x)?, self.negated(z)?);
                [
                    self.by_sign(x, z, minus_z)?,
                    x,
                    self.by_sign(z, minus_x, x)?,
                ]
            }
            vop::V_CUBETC_F32 => {
                let (minus_y, minus_z) = (self.negated(y)?, self.negated(z)?);
                [minus_y, self.by_sign(y, minus_z, z)?, minus_y]
            }
            vop::V_CUBEMA_F32 => [x, y, z],
            _ => return Err(self.untranslated(instruction)),
        };
        let off_z = self.select(y_major, on_y, on_x)?;
        let result = self.select(z_major, on_z, off_z)?;
        if instruction.opcode != vop::V_CUBEMA_F32 {
            return Ok(result);
        }
        let double = self.float_constant(DOUBLE)?;
        self.binary(BinaryOp::FloatMultiply, result, double)
    }
}
