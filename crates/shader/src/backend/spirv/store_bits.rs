//! Stores that replace only some bits of a dword.

use rspirv::spirv::{SelectionControl, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ValueId, ValueKind};

/// SPIR-V's `Device` scope, and no memory semantics.
const DEVICE_SCOPE: u32 = 1;
const RELAXED: u32 = 0;

impl Emitter<'_> {
    /// Emits `body` in a block of its own that only runs when `condition` holds.
    fn when(
        &mut self,
        condition: Word,
        body: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let (then, merge) = (self.builder.id(), self.builder.id());
        self.builder
            .selection_merge(merge, SelectionControl::NONE)
            .map_err(backend_error)?;
        self.builder
            .branch_conditional(condition, then, merge, [])
            .map_err(backend_error)?;
        self.builder
            .begin_block(Some(then))
            .map_err(backend_error)?;
        body(self)?;
        self.builder.branch(merge).map_err(backend_error)?;
        self.builder
            .begin_block(Some(merge))
            .map_err(backend_error)?;
        Ok(())
    }

    /// Clears the masked bits and then sets the value's, each in one atomic step. Other
    /// threads can store the dword's other bits at any time, and lose nothing.
    fn replace_bits(&mut self, pointer: Word, value: Word, mask: Word) -> Result<(), Error> {
        let word = self.types.word;
        let scope = self.builder.constant_bit32(word, DEVICE_SCOPE);
        let semantics = self.builder.constant_bit32(word, RELAXED);
        let kept = self.builder.not(word, None, mask).map_err(backend_error)?;
        let set = self
            .builder
            .bitwise_and(word, None, value, mask)
            .map_err(backend_error)?;
        self.builder
            .atomic_and(word, None, pointer, scope, semantics, kept)
            .map_err(backend_error)?;
        self.builder
            .atomic_or(word, None, pointer, scope, semantics, set)
            .map_err(backend_error)?;
        Ok(())
    }

    fn masked_store(
        &mut self,
        [buffer, dword, value, mask]: [Word; 4],
        whole: bool,
    ) -> Result<(), Error> {
        let (word, boolean) = (self.types.word, self.boolean());
        let (_, element_pointer) = self.buffer_types();
        let zero = self.builder.constant_bit32(word, 0);
        let all = self.builder.constant_bit32(word, u32::MAX);
        let target = |this: &mut Self| {
            this.builder
                .access_chain(element_pointer, None, buffer, [zero, dword])
                .map_err(backend_error)
        };
        if whole {
            let pointer = target(self)?;
            return self
                .builder
                .store(pointer, value, None, [])
                .map_err(backend_error);
        }
        let is_whole = self
            .builder
            .i_equal(boolean, None, mask, all)
            .map_err(backend_error)?;
        let some = self
            .builder
            .i_not_equal(boolean, None, mask, zero)
            .map_err(backend_error)?;
        let is_part = self
            .builder
            .logical_not_equal(boolean, None, some, is_whole)
            .map_err(backend_error)?;
        self.when(is_whole, |this| {
            let pointer = target(this)?;
            this.builder
                .store(pointer, value, None, [])
                .map_err(backend_error)
        })?;
        self.when(is_part, |this| {
            let pointer = target(this)?;
            this.replace_bits(pointer, value, mask)
        })
    }

    /// `Operation::StoreBits`. Its operands are the buffer, the dword, the value and the mask.
    pub(super) fn store_bits(
        &mut self,
        operands: [ValueId; 4],
        guard: Option<ValueId>,
    ) -> Result<(), Error> {
        let mask = &self.program.value(operands[3])?.kind;
        let whole = *mask == ValueKind::Constant(u32::MAX);
        let mut ids = [0; 4];
        for (id, operand) in ids.iter_mut().zip(operands) {
            *id = self.id(operand)?;
        }
        match guard {
            None => self.masked_store(ids, whole),
            Some(guard) => {
                let condition = self.id(guard)?;
                self.when(condition, |this| this.masked_store(ids, whole))
            }
        }
    }
}
