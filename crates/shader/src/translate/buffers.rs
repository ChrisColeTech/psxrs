//! MUBUF: dword loads and stores through a V#.

use super::Translator;
use super::built::Descriptor;
use crate::constants::opcodes::mubuf;
use crate::constants::{
    BUFFER_STRIDE_MASK, BUFFER_STRIDE_SHIFT, BYTE_TO_DWORD_SHIFT, DWORD_BYTES, FIELD_FLAGS,
};
use crate::model::{
    BinaryOp, BufferControl, Control, Error, Instruction, Operand, Operation, ValueId, ValueKind,
};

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

pub(super) fn has_translation(opcode: u16) -> bool {
    LOADS.iter().chain(&STORES).any(|row| row.0 == opcode)
}

impl Translator<'_> {
    /// The V#'s stride field: word 1, bits 16-29.
    fn stride(&mut self, descriptor: &Descriptor) -> Result<ValueId, Error> {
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
    /// when `offen`, plus the scalar offset and the immediate. With both `idxen` and `offen`
    /// the index is in the address register and the offset in the next one.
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
        let load = LOADS.iter().find(|row| row.0 == opcode);
        let Some((_, count)) = load.or_else(|| STORES.iter().find(|row| row.0 == opcode)) else {
            return Err(self.untranslated(instruction));
        };
        let (buffer, descriptor) = self.any_buffer(instruction, instruction.sources[1])?;
        let bytes = self.address(instruction, control, &descriptor)?;
        for index in 0..*count {
            let register = Operand::Vgpr(data.wrapping_add(index));
            let byte_offset = if index == 0 {
                bytes
            } else {
                let step = self.constant(u32::from(index) * DWORD_BYTES as u32)?;
                self.binary(BinaryOp::Add, bytes, step)?
            };
            if load.is_some() {
                let shift = self.constant(BYTE_TO_DWORD_SHIFT)?;
                let dword = self.binary(BinaryOp::ShiftRightLogical, byte_offset, shift)?;
                let value = self.word(ValueKind::BufferWord { buffer, dword })?;
                self.write(instruction, register, value)?;
                continue;
            }
            let value = self.read(instruction, register)?;
            self.check_effect(instruction)?;
            let lane = self.lane()?;
            let guard = (self.known(lane) != Some(true)).then_some(lane);
            self.program.block.push(Operation::StoreDword {
                resource: buffer,
                byte_offset,
                value,
                guard,
            });
        }
        Ok(())
    }
}
