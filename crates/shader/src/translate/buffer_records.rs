//! A compute program's `idxen` buffer accesses: the record index and the byte inside the
//! record, kept apart for the dispatch's check (`RecordAccess`, `buffers.rs`).

use super::super::Translator;
use crate::constants::DWORD_BYTES;
use crate::model::{
    BinaryOp, BufferControl, Error, Instruction, Operand, RecordAccess, ShaderStage, ValueId,
};

impl Translator<'_> {
    /// For a compute program's `idxen` access, its index and its first byte inside the record,
    /// as `address` adds them apart. Only a dispatch's check reads them.
    pub(in crate::translate) fn record(
        &mut self,
        instruction: &Instruction,
        control: BufferControl,
    ) -> Result<Option<(ValueId, ValueId)>, Error> {
        if !control.index_enable || self.binary.stage != ShaderStage::Compute {
            return Ok(None);
        }
        let Operand::Vgpr(register) = instruction.sources[0] else {
            return Err(self.untranslated(instruction));
        };
        let index = self.read(instruction, Operand::Vgpr(register))?;
        let mut inside = self.constant(u32::from(control.offset))?;
        if control.offset_enable {
            let offset = self.read(instruction, Operand::Vgpr(register.wrapping_add(1)))?;
            inside = self.binary(BinaryOp::Add, inside, offset)?;
        }
        if instruction.sources[2] != Operand::Constant(0) {
            let scalar = self.read(instruction, instruction.sources[2])?;
            inside = self.binary(BinaryOp::Add, inside, scalar)?;
        }
        Ok(Some((index, inside)))
    }

    /// Notes where dword `step` of an `idxen` access is (`RecordAccess`), and answers it.
    pub(in crate::translate) fn note_record(
        &mut self,
        record: Option<(ValueId, ValueId)>,
        place: ValueId,
        step: u8,
    ) -> Result<Option<(ValueId, ValueId)>, Error> {
        let Some((index, first)) = record else {
            return Ok(None);
        };
        let inside = match step {
            0 => first,
            _ => {
                let bytes = self.constant(u32::from(step) * DWORD_BYTES as u32)?;
                self.binary(BinaryOp::Add, first, bytes)?
            }
        };
        let access = RecordAccess {
            place,
            index,
            inside,
        };
        self.program.records.push(access);
        Ok(Some((index, inside)))
    }
}
