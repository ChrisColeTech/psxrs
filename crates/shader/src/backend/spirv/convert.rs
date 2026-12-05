//! Conversions between floats, integers and 16-bit floats, and the integer bit operations.

use rspirv::spirv::{GLOp, Op, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, UnaryOp, ValueId};

/// 2^31 and 2^32 as floats, and the largest floats below them.
const SIGNED_LIMIT: f32 = 2_147_483_648.0;
const SIGNED_LAST: f32 = 2_147_483_520.0;
const UNSIGNED_LIMIT: f32 = 4_294_967_296.0;
const UNSIGNED_LAST: f32 = 4_294_967_040.0;

impl Emitter<'_> {
    /// The value as an `OpTypeFloat 32`.
    pub fn float(&mut self, value: ValueId) -> Result<Word, Error> {
        if let Some(id) = self.floats.get(&value.0) {
            return Ok(*id);
        }
        let word = self.id(value)?;
        let float = self
            .builder
            .bitcast(self.types.float, None, word)
            .map_err(backend_error)?;
        self.floats.insert(value.0, float);
        Ok(float)
    }

    /// Records a float result for value `index` and its word view.
    pub fn set_float(&mut self, index: usize, float: Word) -> Result<(), Error> {
        let word = self
            .builder
            .bitcast(self.types.word, None, float)
            .map_err(backend_error)?;
        self.floats.insert(index as u32, float);
        self.ids[index] = Some(word);
        Ok(())
    }

    /// Float to integer the way the hardware does it: toward zero, saturating, NaN to 0.
    /// SPIR-V leaves an out-of-range conversion undefined, so the float is clamped into range
    /// first and the top of the range is patched to the integer maximum.
    fn float_to_integer(&mut self, x: Word, signed: bool) -> Result<Word, Error> {
        let (word, int, boolean) = (self.types.word, self.types.int, self.boolean());
        let (low, last, limit, maximum) = if signed {
            (
                -SIGNED_LIMIT,
                SIGNED_LAST,
                SIGNED_LIMIT,
                i32::MAX.cast_unsigned(),
            )
        } else {
            (0.0, UNSIGNED_LAST, UNSIGNED_LIMIT, u32::MAX)
        };
        let (low, last) = (self.float_constant(low), self.float_constant(last));
        let limit = self.float_constant(limit);
        let clamped = self.glsl(GLOp::NClamp, &[x, low, last])?;
        let converted = if signed {
            let converted = self.instruction(Op::ConvertFToS, int, &[clamped])?;
            self.instruction(Op::Bitcast, word, &[converted])?
        } else {
            self.instruction(Op::ConvertFToU, word, &[clamped])?
        };
        let above = self.instruction(Op::FOrdGreaterThanEqual, boolean, &[x, limit])?;
        let maximum = self.builder.constant_bit32(word, maximum);
        let saturated = self.instruction(Op::Select, word, &[above, maximum, converted])?;
        if !signed {
            // The clamp already sends a NaN to the lower bound, 0.
            return Ok(saturated);
        }
        let nan = self.instruction(Op::IsNan, boolean, &[x])?;
        let zero = self.builder.constant_bit32(word, 0);
        self.instruction(Op::Select, word, &[nan, zero, saturated])
    }

    fn half_to_float(&mut self, packed: Word) -> Result<Word, Error> {
        let vec2 = self.types.vec2;
        let pair = self.glsl_typed(vec2, GLOp::UnpackHalf2x16, &[packed])?;
        self.builder
            .composite_extract(self.types.float, None, pair, [0])
            .map_err(backend_error)
    }

    fn float_to_half(&mut self, x: Word) -> Result<Word, Error> {
        let zero = self.float_constant(0.0);
        let pair = self
            .builder
            .composite_construct(self.types.vec2, None, [x, zero])
            .map_err(backend_error)?;
        self.glsl_typed(self.types.word, GLOp::PackHalf2x16, &[pair])
    }

    /// The unary operations whose source or result is an integer. `None` for the float ones.
    pub(super) fn integer_unary(
        &mut self,
        index: usize,
        op: UnaryOp,
        value: ValueId,
    ) -> Result<Option<()>, Error> {
        let (word, float) = (self.types.word, self.types.float);
        let result = match op {
            UnaryOp::Not => self.instruction(Op::Not, word, &[self.id(value)?])?,
            UnaryOp::BitCount => self.instruction(Op::BitCount, word, &[self.id(value)?])?,
            UnaryOp::BitReverse => self.instruction(Op::BitReverse, word, &[self.id(value)?])?,
            UnaryOp::FloatToSigned | UnaryOp::FloatToUnsigned => {
                let x = self.float(value)?;
                self.float_to_integer(x, op == UnaryOp::FloatToSigned)?
            }
            UnaryOp::FloatToHalf => {
                let x = self.float(value)?;
                self.float_to_half(x)?
            }
            UnaryOp::UnsignedToFloat => {
                let converted = self.instruction(Op::ConvertUToF, float, &[self.id(value)?])?;
                return self.set_float(index, converted).map(Some);
            }
            UnaryOp::SignedToFloat => {
                let signed = self.instruction(Op::Bitcast, self.types.int, &[self.id(value)?])?;
                let converted = self.instruction(Op::ConvertSToF, float, &[signed])?;
                return self.set_float(index, converted).map(Some);
            }
            UnaryOp::HalfToFloat => {
                let converted = self.half_to_float(self.id(value)?)?;
                return self.set_float(index, converted).map(Some);
            }
            _ => return Ok(None),
        };
        self.ids[index] = Some(result);
        Ok(Some(()))
    }
}
