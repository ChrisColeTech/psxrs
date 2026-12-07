//! `v_readlane_b32` of a value that may differ between lanes (`lane_slots.rs`): lane `n` of the
//! wave, as `SubgroupOp::Lane(n)` reads it (`backend/spirv/wave_vote.rs` `wave_lane`). A compute
//! program of waves of 32 or 64 in a group of whole waves; every invocation computes it
//! together (a loop around it turns as often everywhere, and the dispatch can't end inside a
//! group: `lanes_together`), and the scalar is the wave's. Any other read is refused by name.

use crate::constants::{FIELD_REGISTER, WAVE32_LANES, WAVE64_LANES};
use crate::model::{Error, Instruction, ShaderStage, SubgroupOp, ValueId, ValueKind};
use crate::translate::Translator;

impl Translator<'_> {
    pub(super) fn wave_lane_read(
        &mut self,
        instruction: &Instruction,
        (value, lane): (ValueId, u32),
        is_word: bool,
    ) -> Result<(), Error> {
        let waves = [WAVE32_LANES, WAVE64_LANES];
        let (wave, compute) = (self.binary.registers.wave_size, ShaderStage::Compute);
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        let fits = is_word && self.binary.stage == compute && waves.contains(&wave);
        if !fits || !threads.is_multiple_of(wave) {
            let reason = format!("lane {lane} of a value that may differ between lanes");
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        self.lanes_together(instruction, false)?;
        let lane = u8::try_from(lane).map_err(|_| self.untranslated(instruction))?;
        let there = self.word(ValueKind::Subgroup(SubgroupOp::Lane(lane), value))?;
        self.write(instruction, instruction.destination, there)
    }
}
