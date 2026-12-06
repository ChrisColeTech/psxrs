//! The guest map (`constants::guest_map`, `ResourcePlan::guest_map`): its variable and the
//! word arithmetic `guest_word.rs` reads guest dwords with. A module with one addresses
//! memory physically (`PhysicalStorageBuffer64`), as SPIR-V 1.3 does with
//! `SPV_KHR_physical_storage_buffer`.

use rspirv::dr::{InsertPoint, Instruction, Operand};
use rspirv::spirv::{
    AddressingModel, Capability, Decoration, Op, Scope, SelectionControl, StorageClass, Word,
};

use super::{Emitter, backend_error};
use crate::constants::{PHYSICAL_STORAGE_EXTENSION, STORAGE_DESCRIPTOR_SET};
use crate::model::{Error, ResourcePlan};

/// How a module addresses memory: physically when it reads guest memory by address.
pub(super) fn addressing(plan: &ResourcePlan) -> AddressingModel {
    match plan.guest_map {
        Some(_) => AddressingModel::PhysicalStorageBuffer64,
        None => AddressingModel::Logical,
    }
}

impl Emitter<'_> {
    /// The guest map's variable, when the plan has one.
    pub(super) fn declare_guest_map(&mut self) {
        let Some(binding) = self.analysis.discovery.resources.guest_map else {
            return;
        };
        self.builder.extension(PHYSICAL_STORAGE_EXTENSION);
        (self.builder).capability(Capability::PhysicalStorageBufferAddresses);
        let (block_pointer, _) = self.buffer_types();
        let storage = StorageClass::StorageBuffer;
        let variable = self.builder.variable(block_pointer, None, storage, None);
        let set = Operand::LiteralBit32(STORAGE_DESCRIPTOR_SET);
        (self.builder).decorate(variable, Decoration::DescriptorSet, [set]);
        let binding = Operand::LiteralBit32(binding);
        (self.builder).decorate(variable, Decoration::Binding, [binding]);
        self.guest_map = Some(variable);
    }

    /// A pointer to word `index` of the guest map.
    pub(super) fn map_pointer(&mut self, index: Word) -> Result<Word, Error> {
        let variable = (self.guest_map).ok_or_else(|| Error::Spirv("no guest map".into()))?;
        let (_, element) = self.buffer_types();
        let zero = self.uint(0);
        let chain = self
            .builder
            .access_chain(element, None, variable, [zero, index]);
        chain.map_err(backend_error)
    }

    /// Word `index` of the guest map, `index` a word constant.
    pub(super) fn map_word(&mut self, index: Word) -> Result<Word, Error> {
        let pointer = self.map_pointer(index)?;
        let word = self.types.word;
        (self.builder.load(word, None, pointer, None, [])).map_err(backend_error)
    }

    pub(super) fn uint(&mut self, value: u32) -> Word {
        self.builder.constant_bit32(self.types.word, value)
    }

    /// `left op right`, of type `ty`.
    pub(super) fn pair_op(
        &mut self,
        (op, ty): (Op, Word),
        left: Word,
        right: Word,
    ) -> Result<Word, Error> {
        let id = self.builder.id();
        let operands = vec![Operand::IdRef(left), Operand::IdRef(right)];
        let instruction = Instruction::new(op, Some(ty), Some(id), operands);
        (self
            .builder
            .insert_into_block(InsertPoint::End, instruction))
        .map_err(backend_error)?;
        Ok(id)
    }

    /// `left op right` on words.
    pub(super) fn op(&mut self, op: Op, left: Word, right: Word) -> Result<Word, Error> {
        self.pair_op((op, self.types.word), left, right)
    }

    /// A compare (or a logical operation) of two values: a boolean.
    pub(super) fn test(&mut self, op: Op, left: Word, right: Word) -> Result<Word, Error> {
        let boolean = self.builder.type_bool();
        self.pair_op((op, boolean), left, right)
    }

    /// `condition ? if_true : if_false` on words.
    pub(super) fn pick(
        &mut self,
        condition: Word,
        if_true: Word,
        if_false: Word,
    ) -> Result<Word, Error> {
        let word = self.types.word;
        let picked = self
            .builder
            .select(word, None, condition, if_true, if_false);
        picked.map_err(backend_error)
    }

    /// `pointer |= value`, atomically at device scope, when `condition` holds.
    pub(super) fn or_when(
        &mut self,
        condition: Word,
        pointer: Word,
        value: Word,
    ) -> Result<(), Error> {
        let word = self.types.word;
        let scope = self.uint(Scope::Device as u32);
        let semantics = self.uint(0);
        let (then, merge) = (self.builder.id(), self.builder.id());
        let builder = &mut self.builder;
        (builder.selection_merge(merge, SelectionControl::NONE)).map_err(backend_error)?;
        (builder.branch_conditional(condition, then, merge, [])).map_err(backend_error)?;
        builder.begin_block(Some(then)).map_err(backend_error)?;
        (builder.atomic_or(word, None, pointer, scope, semantics, value)).map_err(backend_error)?;
        builder.branch(merge).map_err(backend_error)?;
        builder.begin_block(Some(merge)).map_err(backend_error)?;
        Ok(())
    }
}
