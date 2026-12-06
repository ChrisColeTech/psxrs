//! Registers that hold nothing readable, carried as they are.
//!
//! A copy of a register that holds nothing. GTA VI's programs save M0 before they use it and
//! restore it after (`s_mov_b32 s6, m0` ... `s_mov_b32 m0, s6`), though nothing wrote it:
//! the hardware's entry value is only carried around. The copy holds nothing too, for the same
//! reason, so a real read of it, or of the register it is copied back to, is refused then.
//!
//! **The program's own address** (`s_getpc_b64`): where the program sits in GPU memory isn't
//! known when it is translated. Its compiler takes it to reach data placed after the code
//! (`s_getpc_b64`, then `s_add_u32`/`s_addc_u32` of the distance); GTA VI's programs often
//! never read the result. So the pair holds a reason instead of a value, an add of it holds
//! the same reason (its sum and its carry), and a real read of any of them is refused by it.

use super::Translator;
use super::registers::Slot;
use crate::constants::opcodes::sop2;
use crate::model::{Class, Error, Instruction, Operand};

const PROGRAM_ADDRESS: &str = "the program's own address (s_getpc_b64) isn't known here";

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

    /// `s_getpc_b64`: both registers of the pair hold the reason above.
    pub(super) fn program_address(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Operand::Sgpr(low) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        for register in [low, low.wrapping_add(1)] {
            match self.registers.slot(Operand::Sgpr(register)) {
                Some(slot) => *slot = Slot::Missing(PROGRAM_ADDRESS.into()),
                None => return Err(self.untranslated(instruction)),
            }
        }
        Ok(())
    }

    /// For `s_add_u32` and `s_addc_u32`: when a source (SCC included for the second) holds a
    /// reason instead of a value, the sum and SCC hold it too, and the add is done.
    pub(super) fn added_empty(&mut self, instruction: &Instruction) -> Result<bool, Error> {
        let opcode = instruction.opcode;
        if instruction.class != Class::Sop2
            || ![sop2::S_ADD_U32, sop2::S_ADDC_U32].contains(&opcode)
        {
            return Ok(false);
        }
        let carry = (opcode == sop2::S_ADDC_U32).then_some(Operand::Scc);
        let sources = [instruction.sources[0], instruction.sources[1]];
        let missing = sources.into_iter().chain(carry).find_map(|operand| {
            match self.registers.slot(operand) {
                Some(Slot::Missing(reason)) => Some(reason.clone()),
                _ => None,
            }
        });
        let Some(reason) = missing else {
            return Ok(false);
        };
        for operand in [instruction.destination, Operand::Scc] {
            match self.registers.slot(operand) {
                Some(slot) => *slot = Slot::Missing(reason.clone()),
                None => return Err(self.untranslated(instruction)),
            }
        }
        Ok(true)
    }
}
