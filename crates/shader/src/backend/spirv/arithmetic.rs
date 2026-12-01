use rspirv::spirv::{Decoration, GLOp, Word};

use super::{Emitter, backend_error};
use crate::constants::SHIFT_MASK;
use crate::model::{BinaryOp, Error, ValueId};

impl Emitter<'_> {
    /// A zero operand makes the product 0.0, whatever the other operand is.
    fn legacy_multiply(&mut self, left: Word, right: Word) -> Result<Word, Error> {
        let float = self.types.float;
        let boolean = self.builder.type_bool();
        let zero = self.float_constant(0.0);
        let product = self
            .builder
            .f_mul(float, None, left, right)
            .map_err(backend_error)?;
        self.builder
            .decorate(product, Decoration::NoContraction, []);
        let left_zero = self
            .builder
            .f_ord_equal(boolean, None, left, zero)
            .map_err(backend_error)?;
        let right_zero = self
            .builder
            .f_ord_equal(boolean, None, right, zero)
            .map_err(backend_error)?;
        let either = self
            .builder
            .logical_or(boolean, None, left_zero, right_zero)
            .map_err(backend_error)?;
        self.builder
            .select(float, None, either, zero, product)
            .map_err(backend_error)
    }

    /// Each hardware float instruction rounds on its own, so results carry `NoContraction`.
    fn float_binary(
        &mut self,
        index: usize,
        op: BinaryOp,
        left: ValueId,
        right: ValueId,
    ) -> Result<(), Error> {
        let float = self.types.float;
        let (left, right) = (self.float(left)?, self.float(right)?);
        let id = match op {
            BinaryOp::FloatAdd => self.builder.f_add(float, None, left, right),
            BinaryOp::FloatSubtract => self.builder.f_sub(float, None, left, right),
            BinaryOp::FloatMultiply => self.builder.f_mul(float, None, left, right),
            // NMin and NMax return the number when the other operand is a NaN.
            BinaryOp::FloatMinimum => return self.float_done(index, GLOp::NMin, left, right),
            BinaryOp::FloatMaximum => return self.float_done(index, GLOp::NMax, left, right),
            BinaryOp::LegacyMultiply => {
                let id = self.legacy_multiply(left, right)?;
                return self.set_float(index, id);
            }
            _ => {
                return Err(Error::Spirv(format!(
                    "value {index}: {op:?} is only emitted as the source of a compressed export"
                )));
            }
        }
        .map_err(backend_error)?;
        self.builder.decorate(id, Decoration::NoContraction, []);
        self.set_float(index, id)
    }

    fn float_done(&mut self, index: usize, op: GLOp, left: Word, right: Word) -> Result<(), Error> {
        let id = self.glsl(op, &[left, right])?;
        self.set_float(index, id)
    }

    /// SPIR-V leaves a shift by 32 or more undefined; the hardware uses the low five bits.
    fn shift_amount(&mut self, amount: Word) -> Result<Word, Error> {
        let mask = self.builder.constant_bit32(self.types.word, SHIFT_MASK);
        self.builder
            .bitwise_and(self.types.word, None, amount, mask)
            .map_err(backend_error)
    }

    pub(super) fn binary(
        &mut self,
        index: usize,
        op: BinaryOp,
        left: ValueId,
        right: ValueId,
    ) -> Result<(), Error> {
        if op.is_float() {
            return self.float_binary(index, op, left, right);
        }
        let word = self.types.word;
        let (left, right) = (self.id(left)?, self.id(right)?);
        let builder = &mut self.builder;
        let id = match op {
            BinaryOp::And => builder.bitwise_and(word, None, left, right),
            BinaryOp::Or => builder.bitwise_or(word, None, left, right),
            BinaryOp::Xor => builder.bitwise_xor(word, None, left, right),
            BinaryOp::Add => builder.i_add(word, None, left, right),
            _ => {
                let amount = self.shift_amount(right)?;
                let builder = &mut self.builder;
                match op {
                    BinaryOp::ShiftLeft => builder.shift_left_logical(word, None, left, amount),
                    BinaryOp::ShiftRightLogical => {
                        builder.shift_right_logical(word, None, left, amount)
                    }
                    _ => builder.shift_right_arithmetic(word, None, left, amount),
                }
            }
        }
        .map_err(backend_error)?;
        self.ids[index] = Some(id);
        Ok(())
    }
}
