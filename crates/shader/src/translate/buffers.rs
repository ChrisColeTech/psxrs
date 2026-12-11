//! MUBUF: dword loads and stores through a V#.

#[path = "buffer_records.rs"]
mod buffer_records;

use super::Translator;
use super::built::Descriptor;
use crate::constants::opcodes::mubuf;
use crate::constants::{
    BUFFER_STRIDE_MASK, BUFFER_STRIDE_SHIFT, BYTE_TO_DWORD_SHIFT, DWORD_BYTES, FIELD_FLAGS,
};
use crate::model::{BinaryOp, BufferControl, Control, Error, Instruction, Operand, ValueId};

/// The dwords each load and store opcode moves.
const LOADS: [(u16, u8); 4] = [
    (mubuf::BUFFER_LOAD_DWORD, 1),
    (mubuf::BUFFER_LOAD_DWORDX2, 2),
    (mubuf::BUFFER_LOAD_DWORDX3, 3),
    (mubuf::BUFFER_LOAD_DWORDX4, 4),
];
const STORES: [(u16, u8); 4] = [
    (mubuf::BUFFER_STORE_DWORD, 1),
    (mubuf::BUFFER_STORE_DWORDX2, 2),
    (mubuf::BUFFER_STORE_DWORDX3, 3),
    (mubuf::BUFFER_STORE_DWORDX4, 4),
];

/// The 32-bit buffer atomics gfx7's and gfx10's `mubuf` share (`translate/buffer_atomic.rs`).
pub(super) fn is_atomic(opcode: u16) -> bool {
    (mubuf::BUFFER_ATOMIC_SWAP..=mubuf::BUFFER_ATOMIC_FMAX).contains(&opcode)
}

pub(super) fn has_translation(opcode: u16) -> bool {
    is_atomic(opcode) || LOADS.iter().chain(&STORES).any(|row| row.0 == opcode)
}

impl Translator<'_> {
    /// An `mubuf`/`mtbuf` instruction: a formatted or dword load/store, or a 32-bit buffer atomic.
    pub(super) fn buffer_like(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let opcode = instruction.opcode;
        if crate::formats::typed_load_components(instruction.class, opcode).is_some() {
            return self.typed_load(instruction);
        }
        if is_atomic(opcode) {
            return self.buffer_atomic(instruction, opcode);
        }
        if let Some(index) = opcode
            .checked_sub(mubuf::BUFFER_STORE_FORMAT_X)
            .filter(|index| *index < 4)
        {
            return self.gfx7_formatted_store(instruction, index as u8 + 1);
        }
        self.buffer(instruction)
    }

    /// The V#'s stride field: word 1, bits 16-29.
    pub(super) fn stride(&mut self, descriptor: &Descriptor) -> Result<ValueId, Error> {
        let word = match descriptor {
            Descriptor::Words(first) => {
                let location = first
                    .offset(1)
                    .ok_or_else(|| Error::InvalidIr(format!("no word follows {first}")))?;
                self.draw_value(location)?
            }
            Descriptor::Built(words) => words[1],
        };
        let shift = self.constant(BUFFER_STRIDE_SHIFT)?;
        let mask = self.constant(BUFFER_STRIDE_MASK)?;
        let shifted = self.binary(BinaryOp::ShiftRightLogical, word, shift)?;
        self.binary(BinaryOp::And, shifted, mask)
    }

    /// The byte address inside the buffer: index * stride when `idxen`, plus the VGPR offset
    /// when `offen`, plus the scalar offset and the immediate.
    pub(super) fn address(
        &mut self,
        instruction: &Instruction,
        control: BufferControl,
        descriptor: &Descriptor,
    ) -> Result<ValueId, Error> {
        if control.address64 || control.texture_fail {
            let reason = "addr64 and tfe are not translated";
            return Err(self.error(instruction, FIELD_FLAGS, reason));
        }
        let Operand::Vgpr(mut register) = instruction.sources[0] else {
            return Err(self.untranslated(instruction));
        };
        let mut parts = Vec::new();
        if control.index_enable {
            let index = self.read(instruction, Operand::Vgpr(register))?;
            let stride = self.stride(descriptor)?;
            parts.push(self.binary(BinaryOp::Multiply, index, stride)?);
            register = register.wrapping_add(1);
        }
        if control.offset_enable {
            parts.push(self.read(instruction, Operand::Vgpr(register))?);
        }
        if instruction.sources[2] != Operand::Constant(0) {
            parts.push(self.read(instruction, instruction.sources[2])?);
        }
        if control.offset != 0 || parts.is_empty() {
            parts.push(self.constant(u32::from(control.offset))?);
        }
        let mut bytes = parts[0];
        for part in &parts[1..] {
            bytes = self.binary(BinaryOp::Add, bytes, *part)?;
        }
        Ok(bytes)
    }

    pub(super) fn buffer(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let (Control::Buffer(control), Operand::Vgpr(data)) =
            (instruction.control, instruction.destination)
        else {
            return Err(self.untranslated(instruction));
        };
        let opcode = instruction.opcode;
        if let Some((_, count)) = STORES.iter().find(|row| row.0 == opcode) {
            let registers = (0..*count).map(|index| Operand::Vgpr(data.wrapping_add(index)));
            let values: Result<Vec<_>, _> = registers
                .map(|register| self.read(instruction, register))
                .collect();
            return self.store_dwords(instruction, &values?);
        }
        let Some((_, count)) = LOADS.iter().find(|row| row.0 == opcode) else {
            return Err(self.untranslated(instruction));
        };
        let (buffer, descriptor) = match self.any_buffer(instruction, instruction.sources[1]) {
            Ok(found) => found,
            // A V# loaded at run time (`gfx10/guest/buffer.rs`).
            Err(refused) => {
                return self.loaded_vector(instruction, (control, data, *count), refused);
            }
        };
        let bytes = self.address(instruction, control, &descriptor)?;
        let record = self.record(instruction, control)?;
        for index in 0..*count {
            let register = Operand::Vgpr(data.wrapping_add(index));
            let byte_offset = self.dword_after(bytes, index)?;
            let shift = self.constant(BYTE_TO_DWORD_SHIFT)?;
            let dword = self.binary(BinaryOp::ShiftRightLogical, byte_offset, shift)?;
            self.note_record(record, dword, index)?;
            let on = u32::from(index) * DWORD_BYTES as u32;
            let inside =
                self.inline_inside(instruction, control, (&descriptor, byte_offset), on)?;
            let value = self.range_checked_word(buffer, dword, inside)?;
            self.write(instruction, register, value)?;
        }
        Ok(())
    }
}
