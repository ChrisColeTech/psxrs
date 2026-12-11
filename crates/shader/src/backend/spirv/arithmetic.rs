use rspirv::spirv::{Decoration, GLOp, Op, Word};

use super::{Emitter, backend_error};
use crate::constants::SHIFT_MASK;
use crate::model::{BinaryOp, Error, ShaderStage, ValueId};

impl Emitter<'_> {
    /// Each hardware float instruction rounds on its own. On a device whose compiler rounds
    /// every operation alone (`rounds_each_operation`: MoltenVK with Metal's safe math,
    /// docs/waves/F1.md) that needs nothing in the module. Elsewhere the result carries
    /// `NoContraction`, except in a pixel program (D5, `docs/waves/M7.md` §26): MoltenVK keeps
    /// the decoration by calling an `[[clang::optnone]]` function for every such operation,
    /// which made First Light's lit pixels about 13 times slower and its batches outlast
    /// Metal's watchdog. A pixel program's colour may differ in the last bit where a device
    /// fuses a product into a sum. reference-matched: shadPS4
    /// `backend/spirv/emit_spirv_floating_point.cpp:9-17` (contraction allowed for fragment
    /// and compute stages; vertex stages keep it, so positions agree across pipelines).
    pub(super) fn rounds_alone(&mut self, id: Word) {
        let rounded = self.binary.registers.rounds_each_operation;
        if self.binary.stage != ShaderStage::Pixel && !rounded {
            self.builder.decorate(id, Decoration::NoContraction, []);
        }
    }

    /// `left * right`, rounded on its own. Where the device rounds each operation alone, the
    /// product is `fma(left, right, -0.0)` outside a pixel program: Metal's safe math still
    /// fuses a product written in the same expression as a sum, and SPIRV-Cross writes a
    /// value used once into its user. The fma rounds once, keeps the product's sign of zero
    /// (-0 + -0 is -0, +0 + -0 is +0) and is never fused again (F1.md §2).
    pub(super) fn product(&mut self, left: Word, right: Word) -> Result<Word, Error> {
        let float = self.types.float;
        if self.binary.registers.rounds_each_operation && self.binary.stage != ShaderStage::Pixel {
            let minus_zero = self.float_constant(-0.0);
            return self.glsl(GLOp::Fma, &[left, right, minus_zero]);
        }
        let id = (self.builder.f_mul(float, None, left, right)).map_err(backend_error)?;
        self.rounds_alone(id);
        Ok(id)
    }

    /// A zero operand makes the product 0.0, whatever the other operand is.
    fn legacy_multiply(&mut self, left: Word, right: Word) -> Result<Word, Error> {
        let float = self.types.float;
        let boolean = self.builder.type_bool();
        let zero = self.float_constant(0.0);
        let product = self.product(left, right)?;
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

    /// A float operation, rounded on its own (`rounds_alone`).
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
            BinaryOp::FloatMultiply => {
                let id = self.product(left, right)?;
                return self.set_float(index, id);
            }
            BinaryOp::FloatDivide => self.builder.f_div(float, None, left, right),
            // NMin and NMax return the number when the other operand is a NaN.
            BinaryOp::FloatMinimum => return self.float_done(index, GLOp::NMin, left, right),
            BinaryOp::FloatMaximum => return self.float_done(index, GLOp::NMax, left, right),
            BinaryOp::LegacyMultiply => {
                let id = self.legacy_multiply(left, right)?;
                return self.set_float(index, id);
            }
            other => {
                return Err(Error::Spirv(format!("{other:?} is not a float operation")));
            }
        }
        .map_err(backend_error)?;
        self.rounds_alone(id);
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

    /// The high half of a 64-bit product, and the integer minimum and maximum.
    fn wide_or_ordered(
        &mut self,
        op: BinaryOp,
        left: Word,
        right: Word,
    ) -> Result<Option<Word>, Error> {
        let (word, int) = (self.types.word, self.types.int);
        let signed = matches!(
            op,
            BinaryOp::MultiplyHighSigned | BinaryOp::SignedMinimum | BinaryOp::SignedMaximum
        );
        let (ty, operands) = if signed {
            let left = self.instruction(Op::Bitcast, int, &[left])?;
            let right = self.instruction(Op::Bitcast, int, &[right])?;
            (int, [left, right])
        } else {
            (word, [left, right])
        };
        let result = match op {
            BinaryOp::MultiplyHighUnsigned | BinaryOp::MultiplyHighSigned => {
                let pair = self.builder.type_struct(vec![ty, ty]);
                let multiply = if signed {
                    Op::SMulExtended
                } else {
                    Op::UMulExtended
                };
                let product = self.instruction(multiply, pair, &operands)?;
                self.builder
                    .composite_extract(ty, None, product, [1])
                    .map_err(backend_error)?
            }
            BinaryOp::SignedMinimum => self.glsl_typed(ty, GLOp::SMin, &operands)?,
            BinaryOp::SignedMaximum => self.glsl_typed(ty, GLOp::SMax, &operands)?,
            BinaryOp::UnsignedMinimum => self.glsl_typed(ty, GLOp::UMin, &operands)?,
            BinaryOp::UnsignedMaximum => self.glsl_typed(ty, GLOp::UMax, &operands)?,
            _ => return Ok(None),
        };
        if signed {
            return self.instruction(Op::Bitcast, word, &[result]).map(Some);
        }
        Ok(Some(result))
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
        if let Some(id) = self.wide_or_ordered(op, left, right)? {
            self.ids[index] = Some(id);
            return Ok(());
        }
        let builder = &mut self.builder;
        let id = match op {
            BinaryOp::And => builder.bitwise_and(word, None, left, right),
            BinaryOp::Or => builder.bitwise_or(word, None, left, right),
            BinaryOp::Xor => builder.bitwise_xor(word, None, left, right),
            BinaryOp::Add => builder.i_add(word, None, left, right),
            BinaryOp::Subtract => builder.i_sub(word, None, left, right),
            BinaryOp::Multiply => builder.i_mul(word, None, left, right),
            BinaryOp::UnsignedDivide => builder.u_div(word, None, left, right),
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
