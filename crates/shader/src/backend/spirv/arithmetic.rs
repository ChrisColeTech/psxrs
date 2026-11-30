use rspirv::spirv::{Decoration, Word};

use super::{Emitter, backend_error};
use crate::constants::SHIFT_MASK;
use crate::model::{BinaryOp, Error, UnaryOp, ValueId};

impl Emitter<'_> {
    pub(super) fn unary(&mut self, index: usize, op: UnaryOp, value: ValueId) -> Result<(), Error> {
        let (word, float) = (self.types.word, self.types.float);
        let operand = self.id(value)?;
        match op {
            UnaryOp::Not => {
                let id = self
                    .builder
                    .not(word, None, operand)
                    .map_err(backend_error)?;
                self.ids[index] = Some(id);
                Ok(())
            }
            UnaryOp::UnsignedToFloat => {
                let id = self
                    .builder
                    .convert_u_to_f(float, None, operand)
                    .map_err(backend_error)?;
                self.set_float(index, id)
            }
            UnaryOp::SignedToFloat => {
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
        }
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
            _ => self.builder.f_mul(float, None, left, right),
        }
        .map_err(backend_error)?;
        self.builder.decorate(id, Decoration::NoContraction, []);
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
