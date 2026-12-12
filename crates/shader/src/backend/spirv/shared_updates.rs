//! The shared-memory updates and the group barrier (`shared.rs` has the array), and the
//! Global Data Share's (`Emitter::gds`).

use rspirv::dr::Operand;
use rspirv::spirv::{Decoration, MemorySemantics, Scope, SelectionControl, StorageClass, Word};

use super::{Emitter, backend_error};
use crate::constants::STORAGE_DESCRIPTOR_SET;
use crate::model::{Error, Operation, SharedOp, ValueId};

impl Emitter<'_> {
    /// The Global Data Share's storage buffer, when the plan has a binding for it
    /// (`Operation::Shared { gds }`).
    pub(super) fn declare_gds(&mut self) {
        let uses = self
            .program
            .block
            .iter()
            .any(|op| matches!(op, Operation::Shared { gds: true, .. }));
        let Some(binding) = self.analysis.discovery.resources.gds_binding(uses) else {
            return;
        };
        let (block_pointer, _) = self.buffer_types();
        let variable =
            self.builder
                .variable(block_pointer, None, StorageClass::StorageBuffer, None);
        let set = [Operand::LiteralBit32(STORAGE_DESCRIPTOR_SET)];
        self.builder
            .decorate(variable, Decoration::DescriptorSet, set);
        self.builder.decorate(
            variable,
            Decoration::Binding,
            [Operand::LiteralBit32(binding)],
        );
        self.gds = Some(variable);
    }

    /// The update itself, relaxed and atomic in `scope`; a store is a plain store.
    pub(super) fn update(
        &mut self,
        op: SharedOp,
        pointer: Word,
        (value, compare): (Word, Option<Word>),
        scope: Scope,
    ) -> Result<Option<Word>, Error> {
        let word = self.types.word;
        let scope = self.builder.constant_bit32(word, scope as u32);
        let order = self
            .builder
            .constant_bit32(word, MemorySemantics::NONE.bits());
        let builder = &mut self.builder;
        let found = match op {
            SharedOp::Store => {
                builder
                    .store(pointer, value, None, [])
                    .map_err(backend_error)?;
                return Ok(None);
            }
            SharedOp::Add => builder.atomic_i_add(word, None, pointer, scope, order, value),
            SharedOp::Subtract => builder.atomic_i_sub(word, None, pointer, scope, order, value),
            SharedOp::SignedMinimum => {
                builder.atomic_s_min(word, None, pointer, scope, order, value)
            }
            SharedOp::SignedMaximum => {
                builder.atomic_s_max(word, None, pointer, scope, order, value)
            }
            SharedOp::UnsignedMinimum => {
                builder.atomic_u_min(word, None, pointer, scope, order, value)
            }
            SharedOp::UnsignedMaximum => {
                builder.atomic_u_max(word, None, pointer, scope, order, value)
            }
            SharedOp::And => builder.atomic_and(word, None, pointer, scope, order, value),
            SharedOp::Or => builder.atomic_or(word, None, pointer, scope, order, value),
            SharedOp::Xor => builder.atomic_xor(word, None, pointer, scope, order, value),
            SharedOp::Exchange => builder.atomic_exchange(word, None, pointer, scope, order, value),
            SharedOp::CompareSwap => {
                let compare = compare.ok_or_else(|| {
                    Error::Spirv("a compare-and-swap of shared memory has no comparand".into())
                })?;
                let (equal, unequal) = (order, order);
                builder.atomic_compare_exchange(
                    word, None, pointer, scope, equal, unequal, value, compare,
                )
            }
        };
        found.map(Some).map_err(backend_error)
    }

    /// A group barrier: every thread waits for the group, and what each wrote to shared
    /// memory before it is seen after it; to buffers and images too unless `shared_only`
    /// (a barrier that is there for shared memory alone: the device does less for it).
    pub(super) fn group_barrier(&mut self, shared_only: bool) -> Result<(), Error> {
        let word = self.types.word;
        let scope = self.builder.constant_bit32(word, Scope::Workgroup as u32);
        let rest = MemorySemantics::UNIFORM_MEMORY | MemorySemantics::IMAGE_MEMORY;
        let rest = if shared_only {
            MemorySemantics::NONE
        } else {
            rest
        };
        let seen = MemorySemantics::ACQUIRE_RELEASE | MemorySemantics::WORKGROUP_MEMORY | rest;
        let seen = self.builder.constant_bit32(word, seen.bits());
        self.builder
            .control_barrier(scope, scope, seen)
            .map_err(backend_error)
    }

    /// A store or an update of the Global Data Share's `dword`, where the guard holds; an
    /// update the program reads gives 0 where it didn't run (`Operation::Shared { gds }`). An
    /// update is atomic in `Device` scope: every group of the dispatch shares the counter. It
    /// is the console's own memory, so an access is never out of range here (the binding is
    /// the whole 64 KiB and the device drops a past-it one).
    pub(super) fn gds_effect(
        &mut self,
        op: SharedOp,
        dword: ValueId,
        value: ValueId,
        guard: Option<ValueId>,
        result: Option<ValueId>,
    ) -> Result<(), Error> {
        let variable = self
            .gds
            .ok_or_else(|| Error::Spirv("the Global Data Share was not declared".into()))?;
        let word = self.types.word;
        let (_, element) = self.buffer_types();
        let zero = self.builder.constant_bit32(word, 0);
        let index = self.id(dword)?;
        let pointer = self
            .builder
            .access_chain(element, None, variable, [zero, index])
            .map_err(backend_error)?;
        let stored = self.id(value)?;
        let Some(guard) = guard else {
            let found = self.update(op, pointer, (stored, None), Scope::Device)?;
            if let (Some(result), Some(found)) = (result, found) {
                self.ids[result.0 as usize] = Some(found);
            }
            return Ok(());
        };
        let condition = self.id(guard)?;
        // An update with a value that changes nothing for a lane the guard excludes is one
        // atomic in uniform control flow, which Metal runs: a `Device`-scope atomic inside a
        // divergent branch hung the intro draw (docs/waves/M7.md §22). An operation with no
        // such value (exchange, min, max: the loaded word would be needed) keeps the branch.
        if let Some(no_op) = no_op_value(self, op)? {
            let value = self
                .builder
                .select(word, None, condition, stored, no_op)
                .map_err(backend_error)?;
            let found = self.update(op, pointer, (value, None), Scope::Device)?;
            if let (Some(result), Some(found)) = (result, found) {
                let selected = self
                    .builder
                    .select(word, None, condition, found, zero)
                    .map_err(backend_error)?;
                self.ids[result.0 as usize] = Some(selected);
            }
            return Ok(());
        }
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
        let found = self.update(op, pointer, (stored, None), Scope::Device)?;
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
}

/// The value an atomic `op` takes that leaves the word unchanged, when one exists: zero for
/// add, subtract, or and xor; all ones for and. `None` for exchange, min and max, whose no-op
/// would need the word the atomic is about to change.
fn no_op_value(emitter: &mut Emitter<'_>, op: SharedOp) -> Result<Option<Word>, Error> {
    let value = match op {
        SharedOp::Add | SharedOp::Subtract | SharedOp::Or | SharedOp::Xor => {
            emitter.builder.constant_bit32(emitter.types.word, 0)
        }
        SharedOp::And => emitter.builder.constant_bit32(emitter.types.word, u32::MAX),
        _ => return Ok(None),
    };
    Ok(Some(value))
}
