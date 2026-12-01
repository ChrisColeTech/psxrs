use rspirv::dr::Operand;
use rspirv::spirv::{Capability, Decoration, GLOp, Op, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, TernaryOp, UnaryOp, ValueId};

const GLSL_STD_450: &str = "GLSL.std.450";

impl Emitter<'_> {
    pub(super) fn float_constant(&mut self, value: f32) -> Word {
        self.builder
            .constant_bit32(self.types.float, value.to_bits())
    }

    /// One `GLSL.std.450` instruction with a result of type `ty`.
    pub(super) fn glsl_typed(
        &mut self,
        ty: Word,
        op: GLOp,
        operands: &[Word],
    ) -> Result<Word, Error> {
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
            .ext_inst(ty, None, set, op as u32, operands)
            .map_err(backend_error)
    }

    /// One `GLSL.std.450` instruction on floats.
    pub(super) fn glsl(&mut self, op: GLOp, operands: &[Word]) -> Result<Word, Error> {
        self.glsl_typed(self.types.float, op, operands)
    }

    fn float_unary(&mut self, op: UnaryOp, x: Word) -> Result<Word, Error> {
        let float = self.types.float;
        Ok(match op {
            UnaryOp::Reciprocal => {
                let one = self.float_constant(1.0);
                self.instruction(Op::FDiv, float, &[one, x])?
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
                let radians = self.instruction(Op::FMul, float, &[x, turn])?;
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
            other => {
                return Err(Error::Spirv(format!("{other:?} is not a float operation")));
            }
        })
    }

    pub(super) fn unary(&mut self, index: usize, op: UnaryOp, value: ValueId) -> Result<(), Error> {
        if self.integer_unary(index, op, value)?.is_some() {
            return Ok(());
        }
        let operand = self.float(value)?;
        let id = self.float_unary(op, operand)?;
        self.set_float(index, id)
    }

    /// The quad's one difference of a value between neighbouring pixels: a coarse
    /// derivative, which like the hardware's lane 1 (or 2) minus lane 0 is the same for all
    /// four pixels of the quad. The fine one would give the second row or column its own.
    pub(super) fn quad_difference(
        &mut self,
        index: usize,
        value: ValueId,
        vertical: bool,
    ) -> Result<(), Error> {
        let control = Capability::DerivativeControl;
        let declared = |instruction: &rspirv::dr::Instruction| {
            instruction.operands.first() == Some(&Operand::Capability(control))
        };
        if !self.builder.module_ref().capabilities.iter().any(declared) {
            self.builder.capability(control);
        }
        let op = if vertical {
            Op::DPdyCoarse
        } else {
            Op::DPdxCoarse
        };
        let operand = self.float(value)?;
        let id = self.instruction(op, self.types.float, &[operand])?;
        self.set_float(index, id)
    }

    pub(super) fn ternary(
        &mut self,
        index: usize,
        op: TernaryOp,
        operands: [ValueId; 3],
    ) -> Result<(), Error> {
        let [a, b, c] = operands;
        let floats = [self.float(a)?, self.float(b)?, self.float(c)?];
        let id = match op {
            TernaryOp::FusedMultiplyAdd => self.glsl(GLOp::Fma, &floats)?,
        };
        self.set_float(index, id)
    }
}
