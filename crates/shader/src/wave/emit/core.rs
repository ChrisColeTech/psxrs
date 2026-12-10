//! The emitter's small tools: an instruction by opcode, cached constants, loads and stores,
//! bit casts, and structured `if`s (with a value, through an `OpPhi`).

use rspirv::dr::{InsertPoint, Instruction, Operand};
use rspirv::spirv::{Decoration, GLOp, Op, SelectionControl, Word};

use super::Emitter;
use crate::model::Error;

pub(super) fn spirv_error(error: impl std::fmt::Debug) -> Error {
    Error::Spirv(format!("wave model: {error:?}"))
}

impl Emitter<'_> {
    /// `op` with id operands and a result of type `ty`.
    pub fn op(&mut self, op: Op, ty: Word, args: &[Word]) -> Result<Word, Error> {
        // GCN rounds each VALU result to f32 when it writes the VGPR: a product never fuses
        // into the next sum (W1c.md §4 W-1; the checked backend's `rounds_alone`). A device
        // whose compiler rounds each operation alone needs no decoration, but fuses a product
        // written in the same expression as a sum: there it is `fma(l, r, -0.0)` (F1.md §2).
        let rounded = self.rounds_each_operation;
        if let (true, Op::FMul, [left, right]) = (rounded && ty == self.ty.f32, op, args) {
            let minus_zero = self.fl(-0.0);
            return self.ext(GLOp::Fma, ty, &[*left, *right, minus_zero]);
        }
        let id = self.b.id();
        let operands = args.iter().map(|it| Operand::IdRef(*it)).collect();
        let instruction = Instruction::new(op, Some(ty), Some(id), operands);
        (self.b.insert_into_block(InsertPoint::End, instruction)).map_err(spirv_error)?;
        if matches!(op, Op::FMul | Op::FAdd | Op::FSub) && !rounded {
            self.b.decorate(id, Decoration::NoContraction, []);
        }
        Ok(id)
    }

    /// A word operation.
    pub fn uop(&mut self, op: Op, left: Word, right: Word) -> Result<Word, Error> {
        let ty = self.ty.u32;
        self.op(op, ty, &[left, right])
    }

    /// A comparison or logical operation, to a boolean.
    pub fn test(&mut self, op: Op, left: Word, right: Word) -> Result<Word, Error> {
        let ty = self.ty.bool;
        self.op(op, ty, &[left, right])
    }

    pub fn not(&mut self, value: Word) -> Result<Word, Error> {
        let ty = self.ty.bool;
        self.op(Op::LogicalNot, ty, &[value])
    }

    pub fn constant(&mut self, ty: Word, value: u32) -> Word {
        if let Some(found) = self.constants.get(&(ty, value)) {
            return *found;
        }
        let id = self.b.constant_bit32(ty, value);
        self.constants.insert((ty, value), id);
        id
    }

    pub fn u(&mut self, value: u32) -> Word {
        let ty = self.ty.u32;
        self.constant(ty, value)
    }

    pub fn fl(&mut self, value: f32) -> Word {
        let ty = self.ty.f32;
        self.constant(ty, value.to_bits())
    }

    pub fn truth(&mut self, value: bool) -> Word {
        let ty = self.ty.bool;
        match value {
            true => self.b.constant_true(ty),
            false => self.b.constant_false(ty),
        }
    }

    pub fn select(&mut self, condition: Word, yes: Word, no: Word) -> Result<Word, Error> {
        let ty = self.ty.u32;
        self.op(Op::Select, ty, &[condition, yes, no])
    }

    /// 1 when `condition` holds, else 0.
    pub fn bit_of(&mut self, condition: Word) -> Result<Word, Error> {
        let (one, zero) = (self.u(1), self.u(0));
        self.select(condition, one, zero)
    }

    pub fn nonzero(&mut self, value: Word) -> Result<Word, Error> {
        let zero = self.u(0);
        self.test(Op::INotEqual, value, zero)
    }

    pub fn load(&mut self, pointer: Word) -> Result<Word, Error> {
        let ty = self.ty.u32;
        self.b
            .load(ty, None, pointer, None, [])
            .map_err(spirv_error)
    }

    pub fn store(&mut self, pointer: Word, value: Word) -> Result<(), Error> {
        if self.var.exec.contains(&pointer) {
            self.active_now = None;
        }
        self.b.store(pointer, value, None, []).map_err(spirv_error)
    }

    /// A word's bits as a float.
    pub fn float_of(&mut self, value: Word) -> Result<Word, Error> {
        let ty = self.ty.f32;
        self.op(Op::Bitcast, ty, &[value])
    }

    /// A float's bits as a word.
    pub fn word_of(&mut self, value: Word) -> Result<Word, Error> {
        let ty = self.ty.u32;
        self.op(Op::Bitcast, ty, &[value])
    }

    /// A GLSL.std.450 instruction.
    pub fn ext(&mut self, which: GLOp, ty: Word, args: &[Word]) -> Result<Word, Error> {
        let operands = args.iter().map(|it| Operand::IdRef(*it));
        let glsl = self.glsl;
        (self.b.ext_inst(ty, None, glsl, which as u32, operands)).map_err(spirv_error)
    }

    /// The label of the block being written.
    pub fn label(&self) -> Result<Word, Error> {
        let module = self.b.module_ref();
        let function = self
            .b
            .selected_function()
            .and_then(|it| module.functions.get(it));
        let block = self.b.selected_block().zip(function);
        let block = block.and_then(|(index, function)| function.blocks.get(index));
        let label = block
            .and_then(|it| it.label.as_ref())
            .and_then(|it| it.result_id);
        label.ok_or_else(|| Error::Spirv("wave model: no block is open".into()))
    }

    /// Runs `body` only where `condition` holds.
    pub fn when(
        &mut self,
        condition: Word,
        body: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.when_value(condition, None, |emitter| body(emitter).map(|()| None))
            .map(|_| ())
    }

    /// Runs `body` only where `condition` holds; the result is its value there and
    /// `otherwise` elsewhere (both words).
    pub fn when_value(
        &mut self,
        condition: Word,
        otherwise: Option<Word>,
        body: impl FnOnce(&mut Self) -> Result<Option<Word>, Error>,
    ) -> Result<Option<Word>, Error> {
        let (then, merge) = (self.b.id(), self.b.id());
        let before = self.label()?;
        let b = &mut self.b;
        b.selection_merge(merge, SelectionControl::NONE)
            .map_err(spirv_error)?;
        b.branch_conditional(condition, then, merge, [])
            .map_err(spirv_error)?;
        b.begin_block(Some(then)).map_err(spirv_error)?;
        self.depth += 1;
        let value = body(self);
        self.depth -= 1;
        let value = value?;
        let last = self.label()?;
        self.b.branch(merge).map_err(spirv_error)?;
        self.b.begin_block(Some(merge)).map_err(spirv_error)?;
        match (value, otherwise) {
            (Some(value), Some(otherwise)) => {
                let ty = self.ty.u32;
                let pairs = [(value, last), (otherwise, before)];
                Ok(Some(self.b.phi(ty, None, pairs).map_err(spirv_error)?))
            }
            _ => Ok(None),
        }
    }
}
