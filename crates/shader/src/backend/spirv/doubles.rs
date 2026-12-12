//! `ValueKind::Double`: a gfx7 binary64 operation as a SPIR-V `double` (`Float64`), on a
//! device with `shaderFloat64` (`ShaderRegisters::doubles`; the translator refuses the forms
//! without it). A register pair is a `uvec2`, low word first, bitcast to and from the double.
//! Each result is rounded on its own (`NoContraction`): the hardware fuses nothing.

use rspirv::dr::Operand;
use rspirv::spirv::{Capability, Decoration, GLOp, Op, Word};

use super::{Emitter, backend_error};
use crate::model::{DoubleOp, Error, ValueId};

impl Emitter<'_> {
    fn double_type(&mut self) -> Word {
        let declared = (self.builder.module_ref().capabilities.iter())
            .any(|it| it.operands.first() == Some(&Operand::Capability(Capability::Float64)));
        if !declared {
            self.builder.capability(Capability::Float64);
        }
        self.builder.type_float(64)
    }

    /// The binary64 in the register pair `(low, high)`.
    fn double_of(&mut self, low: ValueId, high: ValueId) -> Result<Word, Error> {
        let (low, high) = (self.id(low)?, self.id(high)?);
        let pair = self.builder.type_vector(self.types.word, 2);
        let words =
            (self.builder.composite_construct(pair, None, [low, high])).map_err(backend_error)?;
        let double = self.double_type();
        self.instruction(Op::Bitcast, double, &[words])
    }

    /// Emits value `index`: one word of `op`'s result.
    pub(in crate::backend::spirv) fn double(
        &mut self,
        index: usize,
        op: DoubleOp,
        words: [ValueId; 6],
        high: bool,
    ) -> Result<(), Error> {
        let double = self.double_type();
        let alone = |emitter: &mut Self, id: Word| {
            emitter.builder.decorate(id, Decoration::NoContraction, []);
            id
        };
        let result = match op {
            DoubleOp::Add | DoubleOp::Multiply => {
                let a = self.double_of(words[0], words[1])?;
                let b = self.double_of(words[2], words[3])?;
                let code = if op == DoubleOp::Add {
                    Op::FAdd
                } else {
                    Op::FMul
                };
                let id = self.instruction(code, double, &[a, b])?;
                alone(self, id)
            }
            DoubleOp::FusedMultiplyAdd => {
                let a = self.double_of(words[0], words[1])?;
                let b = self.double_of(words[2], words[3])?;
                let c = self.double_of(words[4], words[5])?;
                self.glsl_typed(double, GLOp::Fma, &[a, b, c])?
            }
            DoubleOp::Reciprocal => {
                let a = self.double_of(words[0], words[1])?;
                let one = self.builder.constant_bit64(double, 1.0_f64.to_bits());
                let id = self.instruction(Op::FDiv, double, &[one, a])?;
                alone(self, id)
            }
            DoubleOp::FromSigned => {
                let signed =
                    self.instruction(Op::Bitcast, self.types.int, &[self.id(words[0])?])?;
                self.instruction(Op::ConvertSToF, double, &[signed])?
            }
            DoubleOp::FromUnsigned => {
                self.instruction(Op::ConvertUToF, double, &[self.id(words[0])?])?
            }
            DoubleOp::FromFloat => {
                let float = self.float(words[0])?;
                self.instruction(Op::FConvert, double, &[float])?
            }
            DoubleOp::ToFloat => {
                let a = self.double_of(words[0], words[1])?;
                let float = self.instruction(Op::FConvert, self.types.float, &[a])?;
                return self.set_float(index, float);
            }
        };
        let pair = self.builder.type_vector(self.types.word, 2);
        let bits = self.instruction(Op::Bitcast, pair, &[result])?;
        let word = (self
            .builder
            .composite_extract(self.types.word, None, bits, [u32::from(high)]))
        .map_err(backend_error)?;
        self.ids[index] = Some(word);
        Ok(())
    }
}
