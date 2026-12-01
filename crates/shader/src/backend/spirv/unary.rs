use rspirv::dr::Operand;
use rspirv::spirv::{Decoration, GLOp, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, UnaryOp, ValueId};

const GLSL_STD_450: &str = "GLSL.std.450";

impl Emitter<'_> {
    pub(super) fn float_constant(&mut self, value: f32) -> Word {
        self.builder
            .constant_bit32(self.types.float, value.to_bits())
    }

    /// One `GLSL.std.450` instruction on floats.
    pub(super) fn glsl(&mut self, op: GLOp, operands: &[Word]) -> Result<Word, Error> {
        let set = match self.glsl {
            Some(set) => set,
            None => {
                let set = self.builder.ext_inst_import(GLSL_STD_450);
                self.glsl = Some(set);
                set
            }
        };
        let operands: Vec<Operand> = operands.iter().map(|id| Operand::IdRef(*id)).collect();
        self.builder
            .ext_inst(self.types.float, None, set, op as u32, operands)
            .map_err(backend_error)
    }

    fn float_unary(&mut self, op: UnaryOp, x: Word) -> Result<Word, Error> {
        let float = self.types.float;
        Ok(match op {
            UnaryOp::Reciprocal => {
                let one = self.float_constant(1.0);
                self.builder
                    .f_div(float, None, one, x)
                    .map_err(backend_error)?
            }
            UnaryOp::ReciprocalSqrt => self.glsl(GLOp::InverseSqrt, &[x])?,
            UnaryOp::Sqrt => self.glsl(GLOp::Sqrt, &[x])?,
            UnaryOp::Fract => self.glsl(GLOp::Fract, &[x])?,
            UnaryOp::Floor => self.glsl(GLOp::Floor, &[x])?,
            UnaryOp::Ceil => self.glsl(GLOp::Ceil, &[x])?,
            UnaryOp::Trunc => self.glsl(GLOp::Trunc, &[x])?,
            UnaryOp::RoundEven => self.glsl(GLOp::RoundEven, &[x])?,
            UnaryOp::Exp2 => self.glsl(GLOp::Exp2, &[x])?,
            UnaryOp::Log2 => self.glsl(GLOp::Log2, &[x])?,
            UnaryOp::SinTurns | UnaryOp::CosTurns => {
                let turn = self.float_constant(std::f32::consts::TAU);
                let radians = self
                    .builder
                    .f_mul(float, None, x, turn)
                    .map_err(backend_error)?;
                self.builder
                    .decorate(radians, Decoration::NoContraction, []);
                let function = if op == UnaryOp::SinTurns {
                    GLOp::Sin
                } else {
                    GLOp::Cos
                };
                self.glsl(function, &[radians])?
            }
            UnaryOp::Saturate => {
                // NClamp treats a NaN operand as missing, so NaN clamps to the lower bound.
                let (zero, one) = (self.float_constant(0.0), self.float_constant(1.0));
                self.glsl(GLOp::NClamp, &[x, zero, one])?
            }
            UnaryOp::QuantizeHalf => self
                .builder
                .quantize_to_f16(float, None, x)
                .map_err(backend_error)?,
            UnaryOp::Not | UnaryOp::UnsignedToFloat | UnaryOp::SignedToFloat => {
                return Err(Error::Spirv(format!("{op:?} is not a float operation")));
            }
        })
    }

    pub(super) fn unary(&mut self, index: usize, op: UnaryOp, value: ValueId) -> Result<(), Error> {
        let (word, float) = (self.types.word, self.types.float);
        match op {
            UnaryOp::Not => {
                let operand = self.id(value)?;
                let id = self
                    .builder
                    .not(word, None, operand)
                    .map_err(backend_error)?;
                self.ids[index] = Some(id);
                Ok(())
            }
            UnaryOp::UnsignedToFloat => {
                let operand = self.id(value)?;
                let id = self
                    .builder
                    .convert_u_to_f(float, None, operand)
                    .map_err(backend_error)?;
                self.set_float(index, id)
            }
            UnaryOp::SignedToFloat => {
                let operand = self.id(value)?;
                let signed = self
                    .builder
                    .bitcast(self.types.int, None, operand)
                    .map_err(backend_error)?;
                let id = self
                    .builder
                    .convert_s_to_f(float, None, signed)
                    .map_err(backend_error)?;
                self.set_float(index, id)
            }
            _ => {
                let operand = self.float(value)?;
                let id = self.float_unary(op, operand)?;
                self.set_float(index, id)
            }
        }
    }
}
