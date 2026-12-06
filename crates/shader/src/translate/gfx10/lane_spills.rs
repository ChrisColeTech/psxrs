//! A pixel program's VGPR spills to the data share: `s_movk_i32 m0, base`, then
//! `ds_write_addtid_b32 v` and later `ds_read_addtid_b32 v` at the same base. Each lane's
//! dword is at M0's low 16 bits, plus the offset, plus four bytes for each lane before it
//! (`shared_addtid`), so at one base every lane reads only what it wrote itself: the dword is
//! the lane's own, kept beside the registers by its byte address (`Registers::spills`), as
//! `v_writelane_b32` keeps a spilled scalar (`lane_slots.rs`, the same `Kept` rule).
//!
//! - The base is a constant (M0 and the offset); any other is refused.
//! - A write has a rule outside every loop: the loop's carried values don't include it. A
//!   write in a block the lane may skip is read only from a block inside it; a read of a base
//!   nothing wrote, or from elsewhere, is refused.
//!
//! The pixel stage's data share isn't modelled otherwise (the draw's attributes are read by
//! interpolation), so nothing else can meet these dwords in the translation.

use crate::constants::gfx10::FIELD_SHARED;
use crate::model::{Error, Instruction, Operand, ValueKind};
use crate::translate::Translator;
use crate::translate::registers::Kept;

impl Translator<'_> {
    pub(super) fn lane_spill(
        &mut self,
        instruction: &Instruction,
        store: bool,
        offset: u16,
    ) -> Result<(), Error> {
        let m0 = self.read(instruction, Operand::M0)?;
        let ValueKind::Constant(m0) = self.program.value(m0)?.kind else {
            let reason = "a spill to the data share at a base not known has no rule";
            return Err(self.error(instruction, FIELD_SHARED, reason));
        };
        let base = (m0 & 0xffff) + u32::from(offset);
        if store {
            if !self.frames.is_empty() {
                let reason = "a spill to the data share inside a loop has no rule";
                return Err(self.error(instruction, FIELD_SHARED, reason));
            }
            // The store's data is its only source.
            let value = self.read(instruction, instruction.sources[0])?;
            let kept = Kept {
                value: Some(value),
                written: self.active,
                at: instruction.offset,
            };
            self.registers.spills.insert(base, kept);
            return Ok(());
        }
        let found = self.registers.spills.get(&base).copied();
        let Some(Kept {
            value: Some(value),
            written,
            ..
        }) = found
        else {
            let reason = format!("reads the spill at {base:#x}, which nothing wrote");
            return Err(self.error(instruction, FIELD_SHARED, reason));
        };
        let everywhere = self.known(written) == Some(true);
        if !everywhere && !self.implies(self.active, written) {
            let reason = format!("reads the spill at {base:#x}, written in a block it may skip");
            return Err(self.error(instruction, FIELD_SHARED, reason));
        }
        self.write(instruction, instruction.destination, value)
    }
}
