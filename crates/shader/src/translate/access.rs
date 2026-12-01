//! Register reads and writes. A write made while the lane may be off keeps the old value for
//! that case: the hardware leaves an inactive lane's registers alone.

use super::Translator;
use super::registers::Slot;
use crate::constants::{FIELD_OPERAND, FIELD_REGISTER};
use crate::model::{Error, Input, Instruction, Operand, ValueId, ValueKind, ValueType};

impl Translator<'_> {
    fn slot(&mut self, operand: Operand) -> Option<&mut Slot> {
        match operand {
            Operand::Sgpr(index) => self.registers.sgpr.get_mut(usize::from(index)),
            Operand::Vgpr(index) => self.registers.vgpr.get_mut(usize::from(index)),
            Operand::M0 => Some(&mut self.registers.m0),
            Operand::VccHi => Some(&mut self.registers.vcc_hi),
            Operand::VccLo => Some(&mut self.registers.vcc),
            Operand::ExecLo => Some(&mut self.registers.exec),
            Operand::Scc => Some(&mut self.registers.scc),
            _ => None,
        }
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
            Slot::Undefined => {
                let reason = format!("reads {operand:?}, which nothing has written");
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
        let id = self.fetch(instruction, operand)?;
        if self.program.value(id)?.ty == ValueType::Bool {
            let reason = format!("reads {operand:?} as an integer, but it holds a lane mask");
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        Ok(id)
    }

    /// Whether `value` must replace the register's content as it is: the half of an
    /// interpolation pair is only ever read by its partner.
    fn replaces(&self, value: ValueId, old: ValueId) -> Result<bool, Error> {
        let (new, old) = (self.program.value(value)?, self.program.value(old)?);
        // These exist only to be consumed by an interpolation; they have no value to keep.
        let transient = |kind: &ValueKind| {
            matches!(
                kind,
                ValueKind::InterpolationSetup { .. }
                    | ValueKind::Input(Input::Barycentric { .. } | Input::PrimitiveMask)
            )
        };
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
        let old = match self.slot(operand) {
            Some(slot) => slot.clone(),
            None => {
                let reason = format!("destination {operand:?} is not translated");
                return Err(self.error(instruction, FIELD_OPERAND, reason));
            }
        };
        let old = match old {
            _ if self.known(guard) == Some(true) => None,
            Slot::Undefined => None,
            Slot::Value(id) => Some(id),
            Slot::Entry(kind) => Some(self.word(kind)?),
        };
        let stored = match old {
            Some(old) if !self.replaces(value, old)? => self.select(guard, value, old)?,
            _ => value,
        };
        if let Some(slot) = self.slot(operand) {
            *slot = Slot::Value(stored);
        }
        Ok(())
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

    /// Marks a register as holding nothing readable.
    pub(super) fn forget(&mut self, operand: Operand) {
        if let Some(slot) = self.slot(operand) {
            *slot = Slot::Undefined;
        }
    }
}
