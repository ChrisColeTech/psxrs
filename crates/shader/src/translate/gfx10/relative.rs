//! `v_movrels_b32 d, s`: VGPR `d` gets VGPR `s + M0` (RDNA ISA, "VGPR indexing").
//!
//! An index known when translating names its register. Otherwise the read is a choice among
//! every register from `s` on that holds a word here, by comparing M0 with each one's
//! distance from `s`. A register nothing wrote holds what an earlier wave left, which the
//! program can't rely on and nothing here knows: an index that names one, or one past the
//! register file, reads 0. GTA VI's programs index the registers they just filled (a
//! waterfall loop's M0, `translate/waterfall.rs`).

#[path = "relative_write.rs"]
mod write;

use super::COMPARE_EQUAL;
use crate::constants::{FIELD_OPERAND, VGPR_COUNT};
use crate::model::{Domain, Error, Instruction, Operand, ValueKind, ValueType};
use crate::translate::Translator;
use crate::translate::registers::Slot;

impl Translator<'_> {
    pub(super) fn relative_read(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Operand::Vgpr(base) = instruction.sources[0] else {
            let reason = "a relative read from a scalar register has no rule";
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let index = self.read(instruction, Operand::M0)?;
        if let ValueKind::Constant(distance) = self.program.value(index)?.kind {
            let register = u32::from(base).saturating_add(distance);
            let read = match u8::try_from(register) {
                Ok(register) => self.read(instruction, Operand::Vgpr(register))?,
                Err(_) => self.constant(0)?,
            };
            return self.write(instruction, instruction.destination, read);
        }
        let mut read = self.constant(0)?;
        for register in usize::from(base)..VGPR_COUNT {
            let Ok(number) = u8::try_from(register) else {
                break;
            };
            if !self.holds_word(register)? {
                continue;
            }
            let value = self.read(instruction, Operand::Vgpr(number))?;
            let distance = self.constant(u32::from(number - base))?;
            let named = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, index, distance)?;
            read = self.select(named, value, read)?;
        }
        self.write(instruction, instruction.destination, read)
    }

    /// Whether VGPR `register` holds a word a read can take: not a lane bit, and not the
    /// first half of an interpolation, which only its second half reads.
    pub(super) fn holds_word(&self, register: usize) -> Result<bool, Error> {
        let half = |kind: &ValueKind| matches!(kind, ValueKind::InterpolationSetup { .. });
        Ok(match self.registers.vgpr.get(register) {
            Some(Slot::Value(id)) => {
                let value = self.program.value(*id)?;
                value.ty == ValueType::U32 && !half(&value.kind)
            }
            Some(Slot::Entry(kind)) => !half(kind),
            _ => false,
        })
    }
}
