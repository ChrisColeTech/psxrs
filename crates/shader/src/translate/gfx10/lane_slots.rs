//! `v_writelane_b32` and `v_readlane_b32`: one lane of a VGPR, whatever EXEC is. The console's
//! compiler uses them to keep scalar registers in a VGPR's lanes (spills). The translator
//! follows one lane, so a lane written by `v_writelane_b32` is kept beside the register, by
//! its number, until the register is written again (`Registers::lanes`); the register itself
//! then holds nothing a lane could read, and such a read is refused by name.
//!
//! - The lane is a constant, or a register holding one, taken modulo the wave's size (the ISA
//!   reads its low five or six bits). Any other lane is refused.
//! - `v_writelane_b32` has a rule outside every loop (a waterfall loop's body included): the
//!   wave runs it at most once. In a block the followed lane may skip, the wave runs it when
//!   any lane is on there, with the scalars that block computed; so a read sees it only from
//!   a block that lies inside the writer's (the lane ran the write, so the wave did), as
//!   scalar registers are seen (`scalar_seen`, through loops between them too), or one every path to which runs the write
//!   (the control graph: the wave ran it) when the word is the same in every lane (`wave_ran`).
//!   Any other read of that lane is refused.
//! - A lane mask spilled this way is this lane's bit of it (the translator's mask), and its
//!   high half in a wave of 64 is kept as nothing readable; read back, they make the mask
//!   again, as `s_mov_b64` would (`write_mask`).
//! - `v_readlane_b32` of a kept lane is what was put there. Of any other register it is the
//!   register's value when that is the same in every lane, EXEC or not (`same_in_every_lane`
//!   with no select dropped); otherwise it is refused (a wave's OR over its rows, read back
//!   from lanes 15 and 31, is one rule of its own: `lanes/reduce.rs`).

mod lane_wave;

use crate::constants::FIELD_REGISTER;
use std::collections::HashMap;

use crate::model::{Error, Instruction, LogicOp, Operand, ValueId, ValueKind, ValueType};
use crate::translate::Translator;
use crate::translate::registers::{Kept, Slot};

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

    /// What a spill keeps: a word, this lane's bit of a lane mask (EXEC, or a mask in an SGPR
    /// or its pair's low register), or nothing for a wave of 64's high half of one (EXEC's,
    /// or a pair's whose low register holds the mask).
    fn lane_value(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<Option<ValueId>, Error> {
        let high = match operand {
            Operand::ExecHi => true,
            Operand::Sgpr(index) if index % 2 == 1 => {
                self.holds_mask(Operand::Sgpr(index - 1))
                    && self.registers.sgpr.get(usize::from(index)) == Some(&Slot::Undefined)
            }
            _ => false,
        };
        if high && !self.wave32() {
            return Ok(None);
        }
        if self.holds_mask(operand) {
            return self.fetch(instruction, operand).map(Some);
        }
        self.read(instruction, operand).map(Some)
    }

    pub(in crate::translate) fn write_lane(
        &mut self,
        instruction: &Instruction,
    ) -> Result<(), Error> {
        if !self.frames.is_empty() || self.in_waterfall(instruction.offset) {
            let reason = "a lane written where the wave may not run it once has no rule";
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        let register = self.vgpr_number(instruction, instruction.destination)?;
        let value = self.lane_value(instruction, instruction.sources[0])?;
        let lane = self.lane_number(instruction, instruction.sources[1])?;
        // Every other lane keeps its value, which this lane can't see: the register now
        // holds nothing a plain read may take.
        if let Some(slot) = self.registers.vgpr.get_mut(usize::from(register)) {
            *slot = Slot::Undefined;
        }
        // The scalar as this block computed it.
        let value = value.map(|id| self.scalar_seen(id));
        let written = self.active;
        let at = instruction.offset;
        let kept = Kept { value, written, at };
        self.registers.lanes.insert((register, lane), kept);
        Ok(())
    }

    /// Whether a lane can be on where `bit` holds only if it was on where `written` held:
    /// `implies`, and an OR each of whose sides does (where branches of the writer's block
    /// meet again, as in GTA VI's `8d45eb9`), or an AND one of whose sides does.
    pub(in crate::translate) fn ran_inside(
        &self,
        bit: ValueId,
        written: ValueId,
        done: &mut HashMap<ValueId, bool>,
    ) -> bool {
        if self.implies(bit, written) {
            return true;
        }
        if let Some(found) = done.get(&bit) {
            return *found;
        }
        let found = match self
            .program
            .values
            .get(bit.0 as usize)
            .map(|value| &value.kind)
        {
            Some(ValueKind::Logic { op, left, right }) => {
                let (left, right) = (*left, *right);
                let mut side = |part| self.ran_inside(part, written, done);
                match op {
                    LogicOp::And => side(left) || side(right),
                    LogicOp::Or => side(left) && side(right),
                    LogicOp::Xor => false,
                }
            }
            _ => false,
        };
        done.insert(bit, found);
        found
    }

    /// Whether the wave ran the write `kept` records before `instruction` reads it, whichever
    /// lanes were on: every path to the read runs the write first (`LoopPlan::runs_first`, the
    /// write being outside every loop), and what was written is a word the same in every lane,
    /// so the reading lane's copy of it is the wave's (its memory noted, `note_quiet`).
    fn wave_ran(&mut self, instruction: &Instruction, kept: Kept) -> Result<bool, Error> {
        let Some(value) = kept.value else {
            return Ok(false);
        };
        let word = self.program.value(value)?.ty == ValueType::U32;
        if !word || !self.plan.runs_first(kept.at, instruction.offset) {
            return Ok(false);
        }
        if !self.same_in_every_lane(value, None)? {
            return Ok(false);
        }
        self.note_quiet(value, instruction.offset);
        Ok(true)
    }

    pub(in crate::translate) fn read_lane(
        &mut self,
        instruction: &Instruction,
    ) -> Result<(), Error> {
        // A waterfall loop's read of the first lane that remains: the lane's own value.
        if self.waterfall_start(instruction) {
            let own = self.read(instruction, instruction.sources[0])?;
            return self.write(instruction, instruction.destination, own);
        }
        let register = self.vgpr_number(instruction, instruction.sources[0])?;
        let lane = self.lane_number(instruction, instruction.sources[1])?;
        if let Some(kept) = self.registers.lanes.get(&(register, lane)).copied() {
            let everywhere = self.known(kept.written) == Some(true);
            let ran = self.ran_inside(self.active, kept.written, &mut HashMap::new())
                || self.implies_through_loops(self.active, kept.written);
            if !everywhere && !ran && !self.wave_ran(instruction, kept)? {
                let reason = format!("lane {lane}, written in a block this read may run without");
                return Err(self.error(instruction, FIELD_REGISTER, reason));
            }
            let destination = instruction.destination;
            return match kept.value {
                Some(value) if self.program.value(value)?.ty == ValueType::Bool => {
                    self.write_mask(instruction, destination, value)
                }
                Some(value) => self.write(instruction, destination, value),
                None => {
                    self.forget(destination);
                    Ok(())
                }
            };
        }
        self.check_effect(instruction)?;
        self.check_word(instruction, instruction.sources[0])?;
        let value = self.fetch(instruction, instruction.sources[0])?;
        let is_word = self.program.value(value)?.ty == ValueType::U32;
        if is_word && self.same_in_every_lane(value, None)? {
            self.note_quiet(value, instruction.offset);
            return self.write(instruction, instruction.destination, value);
        }
        self.wave_lane_read(instruction, (value, lane), is_word)
    }
}
