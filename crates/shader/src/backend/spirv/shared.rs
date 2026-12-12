//! The group's shared memory: one `Workgroup` array of the group's dwords. An index past its
//! end reads 0 and writes nothing, as the console's LDS does past the group's allocation;
//! the array is never indexed past its end, which Vulkan leaves undefined.

use rspirv::spirv::{Op, Scope, SelectionControl, StorageClass, Word};

use super::{Emitter, Half, backend_error};
use crate::model::{Error, Operation, SharedOp, ValueId, ValueKind};

/// Whether a program touches the group's shared memory (not the Global Data Share).
fn uses_shared(emitter: &Emitter<'_>) -> bool {
    let values = emitter.program.values.iter();
    let read = values
        .into_iter()
        .any(|value| matches!(value.kind, ValueKind::SharedWord { .. }));
    read || emitter
        .program
        .block
        .iter()
        .any(|effect| matches!(effect, Operation::Shared { gds: false, .. }))
}

impl Emitter<'_> {
    /// Declares the array, when the program uses one.
    pub(super) fn declare_shared(&mut self) -> Result<(), Error> {
        if !uses_shared(self) {
            return Ok(());
        }
        // A draw's LDS is a private array per invocation: a fragment shader has no
        // `Workgroup` storage (`translate/draw_shared.rs`).
        let (storage, dwords) = match self.program.draw_shared {
            Some(dwords) => (StorageClass::Private, dwords),
            None => {
                let dwords = self
                    .binary
                    .registers
                    .dispatch
                    .map_or(0, |entry| entry.shared_dwords);
                (StorageClass::Workgroup, dwords)
            }
        };
        if dwords == 0 {
            return Err(Error::Spirv(
                "shared memory in a group that has none".into(),
            ));
        }
        // A cut's second half keeps it in the group-memory buffer (`group_memory.rs`).
        if self.declare_group_buffer(dwords) {
            return Ok(());
        }
        let word = self.types.word;
        let length = self.builder.constant_bit32(word, dwords);
        let array = self.builder.type_array(word, length);
        let pointer = self.builder.type_pointer(None, storage, array);
        let variable = self.builder.variable(pointer, None, storage, None);
        let element = self.builder.type_pointer(None, storage, word);
        self.shared = Some((variable, element, dwords));
        Ok(())
    }

    /// Whether `dword` is inside the array, and the index to use: `dword`, or 0 past it. In a
    /// cut's second half, at the group's place in the group-memory buffer (`group_memory.rs`).
    fn shared_place(&mut self, dword: ValueId) -> Result<(Word, Word, Word), Error> {
        let (variable, element, dwords) = self
            .shared
            .ok_or_else(|| Error::Spirv("shared memory was not declared".into()))?;
        let (word, boolean) = (self.types.word, self.boolean());
        let index = self.id(dword)?;
        let (length, zero) = (
            self.builder.constant_bit32(word, dwords),
            self.builder.constant_bit32(word, 0),
        );
        let inside = self
            .builder
            .u_less_than(boolean, None, index, length)
            .map_err(backend_error)?;
        let index = self
            .builder
            .select(word, None, inside, index, zero)
            .map_err(backend_error)?;
        let pointer = match self.half {
            Some((Half::Second, ..)) => {
                let start = self.group_start()?;
                let placed = self.instruction(Op::IAdd, word, &[start, index])?;
                self.builder
                    .access_chain(element, None, variable, [zero, placed])
            }
            _ => self.builder.access_chain(element, None, variable, [index]),
        };
        Ok((inside, pointer.map_err(backend_error)?, zero))
    }

    pub(super) fn shared_word(&mut self, index: usize, dword: ValueId) -> Result<(), Error> {
        let (inside, pointer, zero) = self.shared_place(dword)?;
        let word = self.types.word;
        let loaded = self
            .builder
            .load(word, None, pointer, None, [])
            .map_err(backend_error)?;
        let value = self
            .builder
            .select(word, None, inside, loaded, zero)
            .map_err(backend_error)?;
        self.ids[index] = Some(value);
        Ok(())
    }

    /// A store or an update, inside the array and where the guard holds. An update the
    /// program reads gives 0 where it didn't run. With `gds` it is the Global Data Share
    /// instead (`gds.rs`).
    pub(super) fn shared_effect(
        &mut self,
        op: SharedOp,
        (dword, value, compare): (ValueId, ValueId, Option<ValueId>),
        guard: Option<ValueId>,
        result: Option<ValueId>,
        gds: bool,
    ) -> Result<(), Error> {
        if gds {
            return self.gds_effect(op, dword, value, guard, result);
        }
        let (inside, pointer, zero) = self.shared_place(dword)?;
        let (word, boolean) = (self.types.word, self.boolean());
        let condition = match guard {
            Some(guard) => {
                let guard = self.id(guard)?;
                self.builder
                    .logical_and(boolean, None, guard, inside)
                    .map_err(backend_error)?
            }
            None => inside,
        };
        let stored = self.id(value)?;
        let compared = compare.map(|compare| self.id(compare)).transpose()?;
        let (then, merge) = (self.builder.id(), self.builder.id());
        let before = self.current_label()?;
        self.builder
            .selection_merge(merge, SelectionControl::NONE)
            .map_err(backend_error)?;
        self.builder
            .branch_conditional(condition, then, merge, [])
            .map_err(backend_error)?;
        self.builder
            .begin_block(Some(then))
            .map_err(backend_error)?;
        let found = self.update(op, pointer, (stored, compared), Scope::Workgroup)?;
        self.builder.branch(merge).map_err(backend_error)?;
        self.builder
            .begin_block(Some(merge))
            .map_err(backend_error)?;
        if let (Some(result), Some(found)) = (result, found) {
            let pairs = [(found, then), (zero, before)];
            let phi = self.builder.phi(word, None, pairs).map_err(backend_error)?;
            self.ids[result.0 as usize] = Some(phi);
        }
        Ok(())
    }

    /// The label of the block being built.
    pub(super) fn current_label(&self) -> Result<Word, Error> {
        let module = self.builder.module_ref();
        let found = self
            .builder
            .selected_function()
            .zip(self.builder.selected_block())
            .and_then(|(function, block)| module.functions.get(function)?.blocks.get(block))
            .and_then(|block| block.label.as_ref()?.result_id);
        found.ok_or_else(|| Error::Spirv("no block is being built".into()))
    }
}
