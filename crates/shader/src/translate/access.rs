//! Register reads and writes. A write made while the lane may be off keeps the old value for
//! that case: the hardware leaves an inactive lane's registers alone.

use super::Translator;
use super::registers::Slot;
use crate::constants::{FIELD_OPERAND, FIELD_REGISTER};
use crate::model::{Error, Generation, Input, Instruction, Operand, ValueId, ValueKind};

/// Values that exist only to be consumed by an interpolation; they have no value to keep.
pub(super) fn transient(kind: &ValueKind) -> bool {
    matches!(
        kind,
        ValueKind::InterpolationSetup { .. }
            | ValueKind::Input(Input::Barycentric { .. } | Input::PrimitiveMask)
    )
}

impl Translator<'_> {
    fn slot(&mut self, operand: Operand) -> Option<&mut Slot> {
        self.registers.slot(operand)
    }

    /// The value a register or constant operand holds, whatever its type.
    pub(super) fn fetch(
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
                if let Some(slot) = self.slot(operand) {
                    *slot = Slot::Value(id);
                }
                Ok(id)
            }
            Slot::Undefined if let Some(word) = self.high_word(instruction, operand)? => Ok(word),
            Slot::Undefined => {
                let reason = format!("reads {operand:?}, which nothing has written");
                Err(self.error(instruction, FIELD_REGISTER, reason))
            }
            Slot::Missing(why) => {
                let reason = format!("reads {operand:?}: {why}");
                Err(self.error(instruction, FIELD_REGISTER, reason))
            }
        }
    }

    /// Reads an operand as a 32-bit word. A register that holds a lane mask is refused.
    pub(super) fn read(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<ValueId, Error> {
        let fetched = self.fetch(instruction, operand)?;
        // gfx10: a lane in this block passed through the last scalar writes around it
        // (`scalar_seen`); the older value is for lanes that never get here.
        let id = match (self.binary.generation, operand) {
            (Generation::Gfx10, operand) if !matches!(operand, Operand::Vgpr(_)) => {
                self.scalar_seen(fetched)
            }
            _ => fetched,
        };
        self.doubts.inexact |= id != fetched;
        self.check_wave_word(instruction, operand, id)?;
        // As a source, SCC is the word 0 or 1 on both consoles.
        if operand == Operand::Scc {
            let doubts = self.in_doubt(operand);
            self.doubts.read.extend(doubts);
            let (one, zero) = (self.constant(1)?, self.constant(0)?);
            return self.select(id, one, zero);
        }
        let id = self.as_word(instruction, operand, (fetched, id))?;
        self.check_word(instruction, operand)?;
        let seen = self.seen(operand, id)?;
        if seen != id || self.has_layers(operand) {
            self.doubts.inexact = true;
        }
        Ok(seen)
    }

    /// What a lane that is on reads from a vector register whose last write ran under a
    /// predicate that holds wherever the reader's does: the value written. The older value
    /// the register kept is for the lanes that were off, and what the reader computes for
    /// those is never used.
    fn seen(&mut self, operand: Operand, mut id: ValueId) -> Result<ValueId, Error> {
        if !matches!(operand, Operand::Vgpr(_)) {
            return Ok(id);
        }
        let mut lane = None;
        while let ValueKind::Select {
            condition, if_true, ..
        } = &self.program.value(id)?.kind
        {
            let (condition, written) = (*condition, *if_true);
            let lane = match lane {
                Some(lane) => lane,
                None => *lane.insert(self.lane()?),
            };
            if !self.implies(lane, condition) {
                break;
            }
            id = written;
        }
        Ok(id)
    }

    /// Whether `value` must replace the register's content as it is: the half of an
    /// interpolation pair is only ever read by its partner.
    fn replaces(&self, value: ValueId, old: ValueId) -> Result<bool, Error> {
        let (new, old) = (self.program.value(value)?, self.program.value(old)?);
        Ok(transient(&new.kind) || transient(&old.kind) || new.ty != old.ty)
    }

    /// Writes a register. Under a predicate that is not known true the register keeps its old
    /// value when the predicate is false: vector registers follow the block and EXEC, scalar
    /// registers the block alone.
    pub(super) fn write(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        value: ValueId,
    ) -> Result<(), Error> {
        let guard = match operand {
            Operand::Vgpr(_) => self.lane()?,
            _ => self.active,
        };
        let Some(old) = self.slot(operand).map(|slot| slot.clone()) else {
            let reason = format!("destination {operand:?} is not translated");
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let mut replaced = matches!(old, Slot::Undefined | Slot::Missing(_));
        let old = match old {
            _ if self.known(guard) == Some(true) => None,
            Slot::Undefined | Slot::Missing(_) => None,
            Slot::Value(id) => Some(id),
            Slot::Entry(kind) => Some(self.word(kind)?),
        };
        // A scalar that follows the wave keeps its old value only where no lane ran the block.
        let kept = self.write_guard(operand, value, guard)?;
        let before = self.program.values.len();
        let stored = match old {
            Some(old) if !self.replaces(value, old)? => self.select(kept, value, old)?,
            Some(_) => {
                replaced = true;
                value
            }
            None => value,
        };
        self.note_exec_write(operand, stored, before);
        self.keep_word(operand, old, (value, stored, guard))?;
        self.note_scalar_join(operand, (value, stored, kept));
        if let Some(slot) = self.slot(operand) {
            *slot = Slot::Value(stored);
        }
        if let Operand::Vgpr(written) = operand {
            self.registers
                .lanes
                .retain(|(register, _), _| *register != written);
        }
        self.record_write(operand, guard, replaced);
        self.drop_split_mask(operand);
        Ok(())
    }

    pub(super) fn current(&self, operand: Operand) -> Option<&ValueKind> {
        let slot = match operand {
            Operand::Vgpr(index) => self.registers.vgpr.get(usize::from(index))?,
            Operand::Sgpr(index) => self.registers.sgpr.get(usize::from(index))?,
            // gfx10 programs keep words, a pointer among them, in VCC's halves.
            Operand::VccLo => &self.registers.vcc,
            Operand::VccHi => &self.registers.vcc_hi,
            _ => return None,
        };
        match slot {
            Slot::Value(id) => self.program.values.get(id.0 as usize).map(|v| &v.kind),
            Slot::Entry(kind) => Some(kind),
            Slot::Undefined | Slot::Missing(_) => None,
        }
    }

    /// Marks a register as holding nothing readable.
    pub(super) fn forget(&mut self, operand: Operand) {
        self.forget_doubts(operand);
        if let Some(slot) = self.slot(operand) {
            *slot = Slot::Undefined;
        }
    }
}
