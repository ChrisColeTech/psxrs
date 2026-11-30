use super::{Emitter, backend_error};
use crate::model::{Error, ExportTarget, Operation, ValueId};

/// A dword store addresses the buffer in bytes; the SPIR-V array is indexed in dwords.
const BYTE_TO_DWORD_SHIFT: u32 = 2;

impl Emitter<'_> {
    fn store_dword(
        &mut self,
        resource: ValueId,
        byte_offset: ValueId,
        value: ValueId,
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
        self.builder
            .store(pointer, stored, None, [])
            .map_err(backend_error)
    }

    /// Channels the export leaves out are written as 0.0.
    fn export(&mut self, target: ExportTarget, values: [Option<ValueId>; 4]) -> Result<(), Error> {
        let variable = self
            .outputs
            .get(&target)
            .copied()
            .ok_or_else(|| Error::Spirv(format!("export {target:?} was not declared")))?;
        let mut channels = [0; 4];
        for (channel, value) in channels.iter_mut().zip(values) {
            *channel = match value {
                Some(value) => self.float(value)?,
                None => self.builder.constant_bit32(self.types.float, 0),
            };
        }
        let vector = self
            .builder
            .composite_construct(self.types.vec4, None, channels)
            .map_err(backend_error)?;
        self.builder
            .store(variable, vector, None, [])
            .map_err(backend_error)
    }

    /// Emits the block's effects in order and returns at `End`.
    pub(super) fn effects(&mut self) -> Result<(), Error> {
        let program = self.program;
        for operation in &program.block {
            match operation {
                Operation::StoreDword {
                    resource,
                    byte_offset,
                    value,
                } => self.store_dword(*resource, *byte_offset, *value)?,
                Operation::Export { target, values } => self.export(*target, *values)?,
                Operation::End => self.builder.ret().map_err(backend_error)?,
            }
        }
        Ok(())
    }
}
