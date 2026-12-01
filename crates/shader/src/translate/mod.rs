mod coverage;
mod export;
mod interpolate;
mod memory;
mod registers;
mod vector;
mod vector_tables;

use std::collections::HashMap;

use crate::constants::opcodes::{sop1, sopp};
use crate::constants::{FIELD_OPCODE, FIELD_OPERAND, FIELD_REGISTER};
use crate::model::{
    Class, Error, Instruction, Operand, Operation, Program, ShaderBinary, ValueId, ValueKind,
    ValueType,
};

pub(crate) use coverage::has_translation;
use registers::{Registers, Slot};

/// Turns decoded instructions into IR, tracking which value every register holds.
pub(crate) struct Translator<'a> {
    pub program: Program,
    binary: &'a ShaderBinary,
    registers: Registers,
    constants: HashMap<u32, ValueId>,
    resources: HashMap<ValueKind, ValueId>,
}

pub(crate) fn translate(
    binary: &ShaderBinary,
    instructions: &[Instruction],
) -> Result<Program, Error> {
    let mut translator = Translator {
        program: Program::default(),
        binary,
        registers: Registers::entry(binary.stage, &binary.registers),
        constants: HashMap::new(),
        resources: HashMap::new(),
    };
    for instruction in instructions {
        translator.instruction(instruction)?;
    }
    Ok(translator.program)
}

impl Translator<'_> {
    fn instruction(&mut self, instruction: &Instruction) -> Result<(), Error> {
        match (instruction.class, instruction.opcode) {
            (Class::Sopp, sopp::S_ENDPGM) => {
                self.program.block.push(Operation::End);
                Ok(())
            }
            // Waits, no-ops and trace markers do nothing a single lane can observe.
            (Class::Sopp, sopp::S_NOP | sopp::S_WAITCNT | sopp::S_TTRACEDATA) => Ok(()),
            (Class::Sop1, sop1::S_MOV_B32) => {
                let value = self.read(instruction, instruction.sources[0])?;
                self.write(instruction, instruction.destination, value)
            }
            (Class::Vop, _) => self.vector(instruction),
            (Class::Vintrp, _) => self.interpolate(instruction),
            (Class::Mubuf, _) => self.buffer(instruction),
            (Class::Mimg, _) => self.image(instruction),
            (Class::Exp, _) => self.export(instruction),
            _ => Err(self.untranslated(instruction)),
        }
    }

    pub(super) fn error(
        &self,
        instruction: &Instruction,
        field: &'static str,
        reason: impl std::fmt::Display,
    ) -> Error {
        Error::decode(
            self.binary.generation,
            instruction.offset,
            field,
            format!("{}: {reason}", instruction.mnemonic()),
        )
    }

    pub(super) fn untranslated(&self, instruction: &Instruction) -> Error {
        self.error(instruction, FIELD_OPCODE, "no translation for this opcode")
    }

    pub(super) fn word(&mut self, kind: ValueKind) -> Result<ValueId, Error> {
        self.program.add_value(ValueType::U32, kind)
    }

    pub(super) fn constant(&mut self, value: u32) -> Result<ValueId, Error> {
        if let Some(id) = self.constants.get(&value) {
            return Ok(*id);
        }
        let id = self.word(ValueKind::Constant(value))?;
        self.constants.insert(value, id);
        Ok(id)
    }

    /// One IR value per distinct resource, however many instructions use it.
    pub(super) fn resource(&mut self, ty: ValueType, kind: ValueKind) -> Result<ValueId, Error> {
        if let Some(id) = self.resources.get(&kind) {
            return Ok(*id);
        }
        let id = self.program.add_value(ty, kind.clone())?;
        self.resources.insert(kind, id);
        Ok(id)
    }

    fn slot(&mut self, operand: Operand) -> Option<&mut Slot> {
        match operand {
            Operand::Sgpr(index) => self.registers.sgpr.get_mut(usize::from(index)),
            Operand::Vgpr(index) => self.registers.vgpr.get_mut(usize::from(index)),
            Operand::M0 => Some(&mut self.registers.m0),
            Operand::VccHi => Some(&mut self.registers.vcc_hi),
            _ => None,
        }
    }

    pub(super) fn read(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<ValueId, Error> {
        if let Operand::Constant(value) = operand {
            return self.constant(value);
        }
        let slot = match self.slot(operand) {
            Some(slot) => slot.clone(),
            None => {
                let reason = format!("source {operand:?} is not translated");
                return Err(self.error(instruction, FIELD_OPERAND, reason));
            }
        };
        match slot {
            Slot::Value(id) => Ok(id),
            Slot::Entry(kind) => {
                let id = self.word(kind)?;
                self.write(instruction, operand, id)?;
                Ok(id)
            }
            Slot::Undefined => {
                let reason = format!("reads {operand:?}, which nothing has written");
                Err(self.error(instruction, FIELD_REGISTER, reason))
            }
        }
    }

    pub(super) fn write(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        value: ValueId,
    ) -> Result<(), Error> {
        match self.slot(operand) {
            Some(slot) => {
                *slot = Slot::Value(value);
                Ok(())
            }
            None => {
                let reason = format!("destination {operand:?} is not translated");
                Err(self.error(instruction, FIELD_OPERAND, reason))
            }
        }
    }

    /// The user-data position of a descriptor held in `count` SGPRs from `first`, when those
    /// registers still hold exactly the draw call's user data.
    pub(super) fn user_data(&self, first: Operand, count: usize) -> Option<u8> {
        let Operand::Sgpr(base) = first else {
            return None;
        };
        let end = u8::try_from(usize::from(base) + count).ok()?;
        let untouched = (base..end)
            .all(|index| self.current(Operand::Sgpr(index)) == Some(&ValueKind::UserData(index)));
        untouched.then_some(base)
    }

    pub(super) fn current(&self, operand: Operand) -> Option<&ValueKind> {
        let slot = match operand {
            Operand::Vgpr(index) => self.registers.vgpr.get(usize::from(index))?,
            Operand::Sgpr(index) => self.registers.sgpr.get(usize::from(index))?,
            _ => return None,
        };
        match slot {
            Slot::Value(id) => self.program.values.get(id.0 as usize).map(|v| &v.kind),
            Slot::Entry(kind) => Some(kind),
            Slot::Undefined => None,
        }
    }
}
