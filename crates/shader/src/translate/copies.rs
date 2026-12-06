//! A copy of a register that holds nothing. GTA VI's programs save M0 before they use it and
//! restore it after (`s_mov_b32 s6, m0` ... `s_mov_b32 m0, s6`), though nothing wrote it:
//! the hardware's entry value is only carried around. The copy holds nothing too, for the same
//! reason, so a real read of it, or of the register it is copied back to, is refused then.

use super::Translator;
use super::registers::Slot;
use crate::model::{Error, Instruction};

impl Translator<'_> {
    /// For `s_mov_b32`: when the source holds nothing, the destination is made to hold the
    /// same nothing, and the move is done.
    pub(super) fn copied_empty(&mut self, instruction: &Instruction) -> Result<bool, Error> {
        let source = self.registers.slot(instruction.sources[0]).cloned();
        let Some(empty @ (Slot::Undefined | Slot::Missing(_))) = source else {
            return Ok(false);
        };
        match self.registers.slot(instruction.destination) {
            Some(slot) => *slot = empty,
            None => return Err(self.untranslated(instruction)),
        }
        Ok(true)
    }
}
