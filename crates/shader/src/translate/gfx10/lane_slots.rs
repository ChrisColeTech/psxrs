//! `v_writelane_b32` and `v_readlane_b32`: one lane of a VGPR, whatever EXEC is. The console's
//! compiler uses them to keep scalar registers in a VGPR's lanes (spills). The translator
//! follows one lane, so a lane written by `v_writelane_b32` is kept beside the register, by
//! its number, until the register is written again (`Registers::lanes`); the register itself
//! then holds nothing a lane could read, and such a read is refused by name.
//!
//! - The lane is a constant, or a register holding one, taken modulo the wave's size (the ISA
//!   reads its low five or six bits). Any other lane is refused.
//! - `v_writelane_b32` has a rule only where the wave surely runs it once: outside every loop
//!   and every branch the followed lane may skip. Elsewhere it is refused by name.
//! - `v_readlane_b32` of a kept lane is what was put there. Of any other register it is the
//!   register's value when that is the same in every lane, EXEC or not (`same_in_every_lane`
//!   with no select dropped); otherwise it is refused.

use crate::constants::FIELD_REGISTER;
use crate::model::{Error, Instruction, Operand, ValueKind, ValueType};
use crate::translate::Translator;
use crate::translate::registers::Slot;

impl Translator<'_> {
    fn lane_number(&mut self, instruction: &Instruction, operand: Operand) -> Result<u32, Error> {
        let lanes = self.binary.registers.wave_size;
        let value = self.fetch(instruction, operand)?;
        match self.program.value(value)?.kind {
            ValueKind::Constant(lane) => Ok(lane & (lanes - 1)),
            _ => {
                let reason = "a lane chosen by a value that isn't a constant has no rule";
                Err(self.error(instruction, FIELD_REGISTER, reason))
            }
        }
    }

    fn vgpr_number(&self, instruction: &Instruction, operand: Operand) -> Result<u8, Error> {
        match operand {
            Operand::Vgpr(number) => Ok(number),
            other => Err(self.error(instruction, FIELD_REGISTER, format!("{other:?}"))),
        }
    }

    pub(super) fn write_lane(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let unconditional = self.frames.is_empty() && self.known(self.active) == Some(true);
        if !unconditional {
            let reason = "a lane written where the wave may not run it once has no rule";
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        let register = self.vgpr_number(instruction, instruction.destination)?;
        let value = self.read(instruction, instruction.sources[0])?;
        let lane = self.lane_number(instruction, instruction.sources[1])?;
        // Every other lane keeps its value, which this lane can't see: the register now
        // holds nothing a plain read may take.
        if let Some(slot) = self.registers.vgpr.get_mut(usize::from(register)) {
            *slot = Slot::Undefined;
        }
        self.registers.lanes.insert((register, lane), value);
        Ok(())
    }

    pub(super) fn read_lane(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let register = self.vgpr_number(instruction, instruction.sources[0])?;
        let lane = self.lane_number(instruction, instruction.sources[1])?;
        if let Some(value) = self.registers.lanes.get(&(register, lane)).copied() {
            return self.write(instruction, instruction.destination, value);
        }
        self.check_effect(instruction)?;
        self.check_word(instruction, instruction.sources[0])?;
        let value = self.fetch(instruction, instruction.sources[0])?;
        let is_word = self.program.value(value)?.ty == ValueType::U32;
        if !is_word || !self.same_in_every_lane(value, None)? {
            let reason = format!("lane {lane} of a value that may differ between lanes");
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        self.write(instruction, instruction.destination, value)
    }
}
