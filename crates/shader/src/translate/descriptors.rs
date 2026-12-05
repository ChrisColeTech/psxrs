//! Draw-call words: user data, the tables it points to (`s_load_dword*`), and the constant
//! buffers read through a V# (`s_buffer_load_dword*`). A descriptor is named by where its
//! first word lives, so the draw can find it again.

use super::Translator;
use crate::constants::opcodes::smrd;
use crate::constants::{
    BUFFER_DESCRIPTOR_DWORDS, BYTE_TO_DWORD_SHIFT, FIELD_OPERAND, FIELD_RESOURCE, POINTER_DWORDS,
};
use crate::model::{
    BinaryOp, Error, Generation, Instruction, Operand, ValueId, ValueKind, ValueType, WordPath,
};

fn table_words(opcode: u16) -> Option<u8> {
    (smrd::S_LOAD_DWORD..=smrd::S_LOAD_DWORDX16)
        .contains(&opcode)
        .then(|| 1 << (opcode - smrd::S_LOAD_DWORD))
}

fn buffer_words(opcode: u16) -> Option<u8> {
    (smrd::S_BUFFER_LOAD_DWORD..=smrd::S_BUFFER_LOAD_DWORDX16)
        .contains(&opcode)
        .then(|| 1 << (opcode - smrd::S_BUFFER_LOAD_DWORD))
}

pub(super) fn has_translation(opcode: u16) -> bool {
    table_words(opcode).or(buffer_words(opcode)).is_some()
}

impl Translator<'_> {
    /// The draw word a register holds. A register written while the lane might be off holds a
    /// select; its user runs under the same predicate, so the written arm is what it sees.
    fn draw_word(&self, operand: Operand) -> Option<WordPath> {
        let mut kind = self.current(operand)?;
        while let ValueKind::Select { if_true, .. } = kind {
            kind = &self.program.values.get(if_true.0 as usize)?.kind;
        }
        match kind {
            ValueKind::UserData(register) => Some(WordPath::user_data(*register)),
            ValueKind::TableWord(path) => Some(path.clone()),
            _ => None,
        }
    }

    /// Where the descriptor held in `dwords` SGPRs from `operand` lives, when those registers
    /// hold consecutive words of the draw call's data.
    pub(super) fn descriptor(
        &self,
        instruction: &Instruction,
        operand: Operand,
        dwords: usize,
    ) -> Result<WordPath, Error> {
        // gfx10 programs also keep a pointer in VCC.
        let register = |index: usize| match operand {
            Operand::Sgpr(base) => Some(Operand::Sgpr(base.saturating_add(index as u8))),
            Operand::VccLo if dwords <= 2 => [Operand::VccLo, Operand::VccHi].get(index).copied(),
            _ => None,
        };
        if register(0).is_none() {
            let reason = format!("{operand:?} cannot hold a descriptor");
            return Err(self.error(instruction, FIELD_RESOURCE, reason));
        }
        let follows = |first: &WordPath, index: usize| {
            let expected = first.offset(index as u32);
            expected.is_some_and(|expected| {
                register(index).and_then(|it| self.draw_word(it)) == Some(expected)
            })
        };
        if let Some(first) = self.draw_word(operand)
            && (1..dwords).all(|index| follows(&first, index))
        {
            return Ok(first);
        }
        // A descriptor that starts in (or right at the end of) user data and runs past what
        // the draw call supplied.
        let supplied = self.binary.registers.user_sgprs.len();
        let user = |base: u8| base.checked_sub(self.binary.first_user_sgpr());
        if let Operand::Sgpr(base) = operand
            && let Some(start) = user(base).map(usize::from)
            && start <= supplied
            && start + dwords > supplied
        {
            return Err(Error::MissingUserSgpr {
                base,
                available: supplied - start,
            });
        }
        let reason = format!("{operand:?} does not hold {dwords} consecutive draw-call words");
        Err(self.error(instruction, FIELD_RESOURCE, reason))
    }

    /// The value of a draw word, one IR value per location.
    pub(super) fn draw_value(&mut self, location: WordPath) -> Result<ValueId, Error> {
        let kind = if location.hops.is_empty() {
            ValueKind::UserData(location.register)
        } else {
            ValueKind::TableWord(location)
        };
        self.resource(ValueType::U32, kind)
    }

    pub(super) fn buffer_resource(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<(ValueId, WordPath), Error> {
        let descriptor = self.descriptor(instruction, operand, BUFFER_DESCRIPTOR_DWORDS)?;
        let kind = ValueKind::Buffer {
            descriptor: descriptor.clone(),
        };
        Ok((self.resource(ValueType::Buffer, kind)?, descriptor))
    }

    /// `s_load_dword*`: words behind the pointer in an SGPR pair, at a constant dword offset,
    /// or on gfx10 also at an offset in bytes from a register.
    fn table_load(&mut self, instruction: &Instruction, count: u8) -> Result<(), Error> {
        let pointer = self.descriptor(instruction, instruction.sources[0], POINTER_DWORDS)?;
        let (offset, generation) = (instruction.sources[1], self.binary.generation);
        let bytes = match (offset, generation) {
            (Operand::Constant(_), _) => None,
            (register, Generation::Gfx10) => Some(self.read(instruction, register)?),
            _ => {
                let reason = "a table load with a register offset is not translated";
                return Err(self.error(instruction, FIELD_OPERAND, reason));
            }
        };
        let Some(registers) = self.loaded(instruction.destination, count) else {
            let reason = "a table load into something other than SGPRs or VCC is not translated";
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        for (index, register) in (0..).zip(registers) {
            let value = match (bytes, offset) {
                (None, Operand::Constant(first)) => {
                    self.draw_value(pointer.behind(first + u32::from(index)))?
                }
                (Some(bytes), _) => self.word(ValueKind::PointerWord {
                    pointer: pointer.clone(),
                    bytes,
                    dword: index,
                })?,
                _ => return Err(self.untranslated(instruction)),
            };
            self.write(instruction, register, value)?;
        }
        Ok(())
    }

    /// The registers a scalar load of `count` words into `destination` writes. gfx10
    /// programs also load words into either half of VCC, or both.
    fn loaded(&self, destination: Operand, count: u8) -> Option<Vec<Operand>> {
        let register = |index: u8| match (destination, self.binary.generation, index) {
            (Operand::Sgpr(first), ..) => Some(Operand::Sgpr(first.saturating_add(index))),
            (Operand::VccLo | Operand::VccHi, Generation::Gfx10, 0) => Some(destination),
            (Operand::VccLo, Generation::Gfx10, 1) => Some(Operand::VccHi),
            _ => None,
        };
        (0..count).map(register).collect()
    }

    /// `s_buffer_load_dword*`: dwords of the buffer a V# describes. An immediate offset counts
    /// dwords, a register offset bytes.
    fn buffer_load(&mut self, instruction: &Instruction, count: u8) -> Result<(), Error> {
        let (buffer, _) = self.any_buffer(instruction, instruction.sources[0])?;
        let Some(registers) = self.loaded(instruction.destination, count) else {
            return Err(self.untranslated(instruction));
        };
        let first = match instruction.sources[1] {
            Operand::Constant(dword) => self.constant(dword)?,
            register => {
                let mut bytes = self.read(instruction, register)?;
                // gfx10 adds a constant of bytes to the register (`lower/memory.rs`).
                if let Operand::Constant(more) = instruction.sources[2] {
                    let more = self.constant(more)?;
                    bytes = self.binary(BinaryOp::Add, bytes, more)?;
                }
                let shift = self.constant(BYTE_TO_DWORD_SHIFT)?;
                self.binary(BinaryOp::ShiftRightLogical, bytes, shift)?
            }
        };
        for (index, register) in (0..).zip(registers) {
            let step = self.constant(index)?;
            let dword = self.binary(BinaryOp::Add, first, step)?;
            self.program.scalar.push(dword);
            let value = self.word(ValueKind::BufferWord { buffer, dword })?;
            self.write(instruction, register, value)?;
        }
        Ok(())
    }

    pub(super) fn scalar_memory(&mut self, instruction: &Instruction) -> Result<(), Error> {
        if let Some(count) = table_words(instruction.opcode) {
            return self.table_load(instruction, count);
        }
        if let Some(count) = buffer_words(instruction.opcode) {
            return self.buffer_load(instruction, count);
        }
        Err(self.untranslated(instruction))
    }
}
