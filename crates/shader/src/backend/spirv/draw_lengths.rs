//! A buffer's length asked once, and a dword load that branches on its bound.
//!
//! A module asked `OpArrayLength` at every guarded access and loaded with two selects (the
//! index, then the value). On Metal that cost First Light's sea pixel module (245 guarded
//! loads) about a third of its draws' device time; one length a buffer at the function's
//! entry and a load in a block entered only inside the range measured 30 to 33% less on the
//! draw bench, with the same texels (`docs/waves/DEV5-FL.md`, step 2). The values are
//! `bounded`'s (decision D4): a load past the range reads 0 and touches no memory.

use rspirv::spirv::{SelectionControl, Word};

use super::super::{Emitter, backend_error};
use crate::model::{Error, Operation, ValueId, ValueKind};

impl Emitter<'_> {
    /// Asks the length of every buffer the program loads from or stores to, in the entry
    /// block, which dominates every access.
    pub(in super::super) fn declare_lengths(&mut self) -> Result<(), Error> {
        let (program, analysis) = (self.program, self.analysis);
        let plan = &analysis.discovery.resources;
        let planned = (plan.buffers.iter().map(|it| it.value))
            .chain(plan.fetched.iter().map(|it| it.value))
            .chain(plan.built.iter().map(|it| it.value));
        for value in planned {
            let loads = |(index, it): (usize, &crate::model::Value)| {
                matches!(&it.kind, ValueKind::BufferWord { buffer, .. } if *buffer == value)
                    && self.is_live(index)
            };
            let stores = |it: &Operation| match it {
                Operation::StoreDword { resource, .. } => *resource == value,
                _ => false,
            };
            let used =
                program.values.iter().enumerate().any(loads) || program.block.iter().any(stores);
            let Some(buffer) = self.ids.get(value.0 as usize).copied().flatten() else {
                continue;
            };
            if used {
                let word = self.types.word;
                let length =
                    (self.builder.array_length(word, None, buffer, 0)).map_err(backend_error)?;
                self.lengths.insert(buffer, length);
            }
        }
        Ok(())
    }

    /// Whether a load of `dword` of `buffer` is proven in range: the dword is a constant below
    /// the dwords the dispatch's binding is known to hold (`ShaderRegisters::buffer_dwords`).
    fn in_range(&self, buffer: ValueId, dword: ValueId) -> bool {
        let kind = self.program.values.get(dword.0 as usize).map(|it| &it.kind);
        let Some(ValueKind::Constant(dword)) = kind else {
            return false;
        };
        let mut buffers = self.analysis.discovery.resources.buffers.iter();
        let Some(binding) = buffers.find(|it| it.value == buffer).map(|it| it.binding) else {
            return false;
        };
        let mut known = self.binary.registers.buffer_dwords.iter();
        known.any(|(at, dwords)| *at == binding && dword < dwords)
    }

    /// Loads one dword of a buffer, in a block entered only when the dword is inside the
    /// buffer; a dword past it reads 0 (`bounded`). A load proven in range (`in_range`) is
    /// loaded unguarded.
    pub(in super::super) fn buffer_word(
        &mut self,
        buffer: ValueId,
        dword: ValueId,
    ) -> Result<Word, Error> {
        let word = self.types.word;
        let (_, element_pointer) = self.buffer_types();
        let proven = self.in_range(buffer, dword);
        let (buffer, index) = (self.id(buffer)?, self.id(dword)?);
        let (addressed, inside) = self.within(buffer, index)?;
        let zero = self.builder.constant_bit32(word, 0);
        if proven {
            let pointer =
                self.builder
                    .access_chain(element_pointer, None, buffer, [zero, addressed]);
            let pointer = pointer.map_err(backend_error)?;
            return (self.builder.load(word, None, pointer, None, [])).map_err(backend_error);
        }
        let before = self.current_label()?;
        let (then, merge) = (self.builder.id(), self.builder.id());
        (self.builder.selection_merge(merge, SelectionControl::NONE)).map_err(backend_error)?;
        (self.builder.branch_conditional(inside, then, merge, [])).map_err(backend_error)?;
        self.builder
            .begin_block(Some(then))
            .map_err(backend_error)?;
        let pointer = self
            .builder
            .access_chain(element_pointer, None, buffer, [zero, addressed])
            .map_err(backend_error)?;
        let loaded = self
            .builder
            .load(word, None, pointer, None, [])
            .map_err(backend_error)?;
        self.builder.branch(merge).map_err(backend_error)?;
        self.builder
            .begin_block(Some(merge))
            .map_err(backend_error)?;
        let pairs = [(loaded, then), (zero, before)];
        (self.builder.phi(word, None, pairs)).map_err(backend_error)
    }
}
