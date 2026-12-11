//! Draw-call data the program computes with: the block of user-data and table words, and
//! dword reads from the buffers its V#s describe.

use rspirv::dr::Operand;
use rspirv::spirv::{Decoration, StorageClass, Word};

use super::threads::THREAD_LIMIT_WORDS;
use super::{Emitter, backend_error};
use crate::constants::{BYTE_TO_DWORD_SHIFT, DWORD_BYTES, STORAGE_DESCRIPTOR_SET};
use crate::model::{Error, FetchedWord, ValueId, WordPath};

impl Emitter<'_> {
    /// One uniform block holding every draw word the program reads, in plan order.
    pub(super) fn declare_words(&mut self) -> Result<(), Error> {
        let analysis = self.analysis;
        let plan = &analysis.discovery.resources;
        let Some(binding) = plan.words_binding else {
            return Ok(());
        };
        // One member per word, four bytes apart: an array of words in a uniform block would
        // have to be sixteen bytes apart.
        let word = self.types.word;
        let limits = plan.thread_limits.map_or(0, |_| THREAD_LIMIT_WORDS);
        let offsets = plan.offsets.map_or(0, |_| plan.buffers.len());
        let count = plan.words.len() + plan.fetched.len() * FetchedWord::COUNT + limits + offsets;
        let block = self.builder.type_struct(vec![word; count]);
        self.builder.decorate(block, Decoration::Block, []);
        for index in (0..).take(count) {
            let offset = index * DWORD_BYTES as u32;
            self.builder.member_decorate(
                block,
                index,
                Decoration::Offset,
                [Operand::LiteralBit32(offset)],
            );
        }
        let pointer = self
            .builder
            .type_pointer(None, StorageClass::Uniform, block);
        let variable = self
            .builder
            .variable(pointer, None, StorageClass::Uniform, None);
        let set = [Operand::LiteralBit32(STORAGE_DESCRIPTOR_SET)];
        self.builder
            .decorate(variable, Decoration::DescriptorSet, set);
        self.builder.decorate(
            variable,
            Decoration::Binding,
            [Operand::LiteralBit32(binding)],
        );
        self.words = Some(variable);
        Ok(())
    }

    /// Loads the draw word at `location` from the block.
    pub(super) fn draw_word(&mut self, location: &WordPath) -> Result<Word, Error> {
        let analysis = self.analysis;
        let planned = analysis
            .discovery
            .resources
            .words
            .iter()
            .find(|word| &word.location == location);
        let planned = planned
            .ok_or_else(|| Error::Spirv(format!("draw word at {location} is not in the plan")))?;
        self.block_word(planned.index)
    }

    /// Loads one of the words the draw supplies for a formatted load.
    pub(super) fn fetched_word(&mut self, load: u32, word: FetchedWord) -> Result<Word, Error> {
        let analysis = self.analysis;
        let mut fetched = analysis.discovery.resources.fetched.iter();
        let planned = fetched.find(|planned| planned.load == load);
        let planned = planned
            .ok_or_else(|| Error::Spirv(format!("formatted load {load} is not in the plan")))?;
        self.block_word(planned.first_word + word as u32)
    }

    pub(super) fn block_word(&mut self, member: u32) -> Result<Word, Error> {
        let variable = self
            .words
            .ok_or_else(|| Error::Spirv("the word block was not declared".into()))?;
        let word = self.types.word;
        let element = self.builder.type_pointer(None, StorageClass::Uniform, word);
        let index = self.builder.constant_bit32(word, member);
        let pointer = self
            .builder
            .access_chain(element, None, variable, [index])
            .map_err(backend_error)?;
        self.builder
            .load(word, None, pointer, None, [])
            .map_err(backend_error)
    }

    /// Loads one dword of a buffer; a dword past the buffer reads 0 (`bounded`).
    pub(super) fn buffer_word(&mut self, buffer: ValueId, dword: ValueId) -> Result<Word, Error> {
        let word = self.types.word;
        let (_, element_pointer) = self.buffer_types();
        let (buffer, index) = (self.id(buffer)?, self.id(dword)?);
        let (index, inside) = self.bounded(buffer, index)?;
        let zero = self.builder.constant_bit32(word, 0);
        let pointer = self
            .builder
            .access_chain(element_pointer, None, buffer, [zero, index])
            .map_err(backend_error)?;
        let loaded = self
            .builder
            .load(word, None, pointer, None, [])
            .map_err(backend_error)?;
        self.builder
            .select(word, None, inside, loaded, zero)
            .map_err(backend_error)
    }

    /// Stores one dword of a buffer at a byte offset, only when the guard holds; a dword past
    /// the buffer is dropped (`bounded`).
    pub(super) fn store_dword(
        &mut self,
        resource: ValueId,
        byte_offset: ValueId,
        value: ValueId,
        guard: Option<ValueId>,
    ) -> Result<(), Error> {
        let word = self.types.word;
        let (_, element_pointer) = self.buffer_types();
        let (buffer, byte_offset, stored) =
            (self.id(resource)?, self.id(byte_offset)?, self.id(value)?);
        let shift = self.builder.constant_bit32(word, BYTE_TO_DWORD_SHIFT);
        let zero = self.builder.constant_bit32(word, 0);
        let index = self
            .builder
            .shift_right_logical(word, None, byte_offset, shift)
            .map_err(backend_error)?;
        let (index, mut condition) = self.bounded(buffer, index)?;
        if let Some(guard) = guard {
            let (boolean, guard) = (self.boolean(), self.id(guard)?);
            condition = self
                .builder
                .logical_and(boolean, None, guard, condition)
                .map_err(backend_error)?;
        }
        let pointer = self
            .builder
            .access_chain(element_pointer, None, buffer, [zero, index])
            .map_err(backend_error)?;
        self.store_if(pointer, stored, Some(condition))
    }

    /// A buffer's dword `index` as GCN bounds it (decision D4: a load past the V#'s range
    /// reads 0, a store past it is dropped): the index to address with, 0 when it is outside,
    /// and whether it is inside. The bound buffer holds exactly the V#'s range (`num_records`
    /// times the stride, or `num_records` bytes without one), so its runtime array's length is
    /// that range in dwords. Metal checks no shader buffer access, so nothing past it may reach
    /// the device. reference-matched: shadPS4 `shader_recompiler/backend/spirv/
    /// spirv_emit_context.cpp:228-245` (`GetBufferSize`, the same range). A binding that starts
    /// before the V#'s base is that much longer, and is addressed past it (`offsets.rs`).
    pub(super) fn bounded(&mut self, buffer: Word, index: Word) -> Result<(Word, Word), Error> {
        let (word, boolean) = (self.types.word, self.boolean());
        let length = self
            .builder
            .array_length(word, None, buffer, 0)
            .map_err(backend_error)?;
        let (limit, addressed) = self.offset_by_binding(buffer, index, length)?;
        let inside = self
            .builder
            .u_less_than(boolean, None, index, limit)
            .map_err(backend_error)?;
        let zero = self.builder.constant_bit32(word, 0);
        let index = self
            .builder
            .select(word, None, inside, addressed, zero)
            .map_err(backend_error)?;
        Ok((index, inside))
    }
}

#[path = "draw_offsets.rs"]
mod offsets;
