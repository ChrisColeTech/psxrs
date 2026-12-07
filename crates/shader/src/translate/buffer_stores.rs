//! MUBUF stores of words the translator has made: a dword store's registers, or the dwords of
//! a formatted store's element (`gfx10/formatted_store.rs`).

use super::Translator;
use crate::constants::DWORD_BYTES;
use crate::model::{BinaryOp, Control, Error, Instruction, Operation, ValueId};

impl Translator<'_> {
    /// The byte `index` dwords after `bytes`.
    pub(super) fn dword_after(&mut self, bytes: ValueId, index: u8) -> Result<ValueId, Error> {
        if index == 0 {
            return Ok(bytes);
        }
        let step = self.constant(u32::from(index) * DWORD_BYTES as u32)?;
        self.binary(BinaryOp::Add, bytes, step)
    }

    /// Stores `values` as consecutive dwords from the address of `instruction`.
    pub(super) fn store_dwords(
        &mut self,
        instruction: &Instruction,
        values: &[ValueId],
    ) -> Result<(), Error> {
        let Control::Buffer(control) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        let (buffer, descriptor) = self.any_buffer(instruction, instruction.sources[1])?;
        let bytes = self.address(instruction, control, &descriptor)?;
        let record = self.record(instruction, control)?;
        for (index, value) in (0..).zip(values.iter().copied()) {
            let byte_offset = self.dword_after(bytes, index)?;
            let step = self.note_record(record, byte_offset, index)?;
            self.check_effect(instruction)?;
            let lane = self.lane()?;
            let lane = self.slot_guard(&descriptor, (step, byte_offset), lane)?;
            let step = u32::from(index) * DWORD_BYTES as u32;
            let inside =
                self.inline_inside(instruction, control, (&descriptor, byte_offset), step)?;
            let lane = match inside {
                Some(inside) => {
                    self.program.guarded.push(byte_offset);
                    self.and(lane, inside)?
                }
                None => lane,
            };
            let guard = (self.known(lane) != Some(true)).then_some(lane);
            self.program.block.push(Operation::StoreDword {
                resource: buffer,
                byte_offset,
                value,
                guard,
                update: None,
            });
        }
        Ok(())
    }
}
