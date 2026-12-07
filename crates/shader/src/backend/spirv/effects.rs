use rspirv::spirv::{SelectionControl, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ExportTarget, Operation, ValueId};

/// A dword store addresses the buffer in bytes; the SPIR-V array is indexed in dwords.
const BYTE_TO_DWORD_SHIFT: u32 = 2;

impl Emitter<'_> {
    /// Stores `object` through `pointer`, only when the guard holds. Everything the store
    /// needs is computed before the branch, so no value is defined inside the guarded block.
    fn store(&mut self, pointer: Word, object: Word, guard: Option<ValueId>) -> Result<(), Error> {
        let Some(guard) = guard else {
            return self
                .builder
                .store(pointer, object, None, [])
                .map_err(backend_error);
        };
        let condition = self.id(guard)?;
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
        self.builder
            .store(pointer, object, None, [])
            .map_err(backend_error)?;
        self.builder.branch(merge).map_err(backend_error)?;
        self.builder
            .begin_block(Some(merge))
            .map_err(backend_error)?;
        Ok(())
    }

    /// Ends the invocation without writing anything unless `unless` holds.
    fn discard(&mut self, unless: ValueId) -> Result<(), Error> {
        let condition = self.id(unless)?;
        let (kill, merge) = (self.builder.id(), self.builder.id());
        self.builder
            .selection_merge(merge, SelectionControl::NONE)
            .map_err(backend_error)?;
        self.builder
            .branch_conditional(condition, merge, kill, [])
            .map_err(backend_error)?;
        self.builder
            .begin_block(Some(kill))
            .map_err(backend_error)?;
        self.builder.kill().map_err(backend_error)?;
        self.builder
            .begin_block(Some(merge))
            .map_err(backend_error)?;
        Ok(())
    }

    fn store_dword(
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
        let pointer = self
            .builder
            .access_chain(element_pointer, None, buffer, [zero, index])
            .map_err(backend_error)?;
        self.store(pointer, stored, guard)
    }

    /// Channels the export leaves out are written as 0.0.
    fn export(
        &mut self,
        target: ExportTarget,
        values: [Option<ValueId>; 4],
        guard: Option<ValueId>,
    ) -> Result<(), Error> {
        let variable = self
            .outputs
            .get(&target)
            .copied()
            .ok_or_else(|| Error::Spirv(format!("export {target:?} was not declared")))?;
        if target == ExportTarget::Depth {
            let depth = match values[0] {
                Some(value) => self.float(value)?,
                None => return Err(Error::Spirv("a depth export without channel x".into())),
            };
            return self.store(variable, depth, guard);
        }
        if matches!(
            target,
            ExportTarget::Layer | ExportTarget::Primitive | ExportTarget::MeshCounts
        ) {
            let layer = match values[0] {
                Some(value) => self.id(value)?,
                None => return Err(Error::Spirv("a layer export without channel x".into())),
            };
            return self.store(variable, layer, guard);
        }
        let integer = self.integer_channel(target);
        let mut channels = [0; 4];
        for (channel, value) in channels.iter_mut().zip(values) {
            *channel = match (value, integer) {
                (Some(value), None) => self.float(value)?,
                (Some(value), Some(ty)) if ty == self.types.word => self.id(value)?,
                (Some(value), Some(ty)) => {
                    let word = self.id(value)?;
                    self.builder
                        .bitcast(ty, None, word)
                        .map_err(backend_error)?
                }
                (None, ty) => {
                    let ty = ty.unwrap_or(self.types.float);
                    self.builder.constant_bit32(ty, 0)
                }
            };
        }
        let vector = match integer {
            Some(channel) => self.builder.type_vector(channel, 4),
            None => self.types.vec4,
        };
        let vector = self
            .builder
            .composite_construct(vector, None, channels)
            .map_err(backend_error)?;
        self.store(variable, vector, guard)
    }

    /// Emits a stretch of the block's effects in order and returns at `End`.
    pub(super) fn effects(&mut self, range: std::ops::Range<usize>) -> Result<(), Error> {
        let program = self.program;
        for operation in program.block.get(range).unwrap_or_default() {
            match operation {
                Operation::StoreDword {
                    resource,
                    byte_offset,
                    value,
                    guard,
                    update: None,
                } => self.store_dword(*resource, *byte_offset, *value, *guard)?,
                Operation::StoreDword {
                    resource,
                    byte_offset,
                    value,
                    guard,
                    update: Some(update),
                } => self.update_dword((*resource, *byte_offset, *value), *guard, *update)?,
                Operation::StoreTexel {
                    image,
                    coordinates,
                    values,
                    guard,
                    ..
                } => self.store_texel(*image, coordinates, *values, *guard)?,
                Operation::AtomicTexel {
                    image,
                    coordinates,
                    op,
                    value,
                    guard,
                    result,
                } => self.atomic_texel(*image, coordinates, (*op, *value), (*guard, *result))?,
                Operation::Export {
                    target,
                    values,
                    guard,
                } => self.export(*target, *values, *guard)?,
                Operation::Discard { unless } => self.discard(*unless)?,
                Operation::Shared {
                    op,
                    dword,
                    value,
                    compare,
                    guard,
                    result,
                } => self.shared_effect(*op, (*dword, *value, *compare), *guard, *result)?,
                Operation::Barrier { group: true, .. } => self.group_barrier()?,
                // Only orders this thread's values after its effects (`loops.rs`, `stretch`).
                Operation::Barrier { group: false, .. } => {}
                Operation::End => self.end_program()?,
            }
        }
        Ok(())
    }
}
