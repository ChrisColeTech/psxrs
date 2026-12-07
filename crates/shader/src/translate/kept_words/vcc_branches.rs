//! `s_cbranch_vccz`/`vccnz`: the console branches where no lane's VCC bit is set, and
//! otherwise runs the block in every lane on; the translator takes each lane's own bit. That
//! is the hardware's way only where the bit is the same in every lane on. On the device a VCC
//! set in 5 lanes of 64 left the other 59 without the block's vector and scalar writes (`gpu
//! gfx10_vccz`, shaped like GTA VI's first dispatch 373d02fd). So the bit counts as the wave's
//! for `wave_words.rs` only where, as a lane that is on has it, it is the same in every lane
//! (`same_in_every_lane`, its memory noted). gfx10 only.
//!
//! **Not refused here:** the branch itself, whose vector writes have the same fault where the
//! lanes disagree. Refusing every VCC branch not shown the same in every lane would refuse
//! 1,510 GTA VI programs that pass now (RDNA.md, "Successor 13, batch 6"): the lead's call.

use crate::model::{Error, Generation, Instruction, ValueId, ValueKind};
use crate::translate::Translator;

impl Translator<'_> {
    /// Notes a VCC branch's bit as the wave's where it is the same in every lane on (above).
    pub(in crate::translate) fn note_vcc_branch(
        &mut self,
        instruction: &Instruction,
        bit: ValueId,
    ) -> Result<(), Error> {
        if self.binary.generation != Generation::Gfx10 {
            return Ok(());
        }
        let lane = self.lane()?;
        let mut on = bit;
        while let Some(ValueKind::Select {
            condition, if_true, ..
        }) = self.kind_of(on)
        {
            if !self.implies(lane, *condition) && !self.implies_through_loops(lane, *condition) {
                break;
            }
            on = *if_true;
        }
        if !self.same_in_every_lane(on, None)? {
            return Ok(());
        }
        self.note_quiet(on, instruction.offset);
        let seen = self.seen_where(bit, self.active)?;
        let branches = &mut self.registers.kept.wave.vcc_branches;
        branches.extend([Some(bit), Some(on), seen].into_iter().flatten());
        Ok(())
    }
}
