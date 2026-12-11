//! `v_readlane_b32` of a value that may differ between lanes (`lane_slots.rs`): lane `n` of the
//! wave, as `SubgroupOp::Lane(n)` reads it (`backend/spirv/wave_vote.rs` `wave_lane`). A compute
//! program of waves of 32 or 64 in a group of whole waves; every invocation computes it
//! together (a loop around it turns as often everywhere, and the dispatch can't end inside a
//! group: `lanes_together`), and the scalar is the wave's. Any other read is refused by name.

use crate::constants::{COMPARE_EQUAL, FIELD_REGISTER, WAVE32_LANES, WAVE64_LANES};
use crate::model::{
    Domain, Error, Generation, Instruction, ShaderStage, SubgroupOp, ValueId, ValueKind, ValueType,
};
use crate::translate::Translator;
use crate::translate::registers::Slot;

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

    /// The register `v_writelane_b32` leaves. In a gfx7 dispatch, when it held a word, lane
    /// `lane` of the wave takes the scalar wherever its wave ran the instruction (any lane on:
    /// EXEC doesn't gate it) and every other lane keeps its own (docs/waves/W2c.md §2).
    /// Anywhere else the register then holds nothing a plain read may take.
    pub(super) fn written_lane(
        &mut self,
        instruction: &Instruction,
        (register, value): (u8, Option<ValueId>),
        lane: u32,
    ) -> Result<(), Error> {
        let old = match self.registers.vgpr.get(usize::from(register)) {
            Some(Slot::Value(old)) => Some(*old),
            _ => None,
        };
        let new = self.written_lane_word(instruction, (old, value), lane)?;
        if let Some(slot) = self.registers.vgpr.get_mut(usize::from(register)) {
            *slot = new.map_or(Slot::Undefined, Slot::Value);
        }
        Ok(())
    }

    fn written_lane_word(
        &mut self,
        instruction: &Instruction,
        (old, value): (Option<ValueId>, Option<ValueId>),
        lane: u32,
    ) -> Result<Option<ValueId>, Error> {
        let dispatch = self.binary.generation == Generation::Gfx7
            && self.binary.stage == ShaderStage::Compute
            && self.binary.registers.wave_size == WAVE64_LANES;
        let (Some(old), Some(value), true) = (old, value, dispatch) else {
            return Ok(None);
        };
        let word = |it: ValueId, this: &Self| {
            (this.program.value(it)).map(|found| found.ty == ValueType::U32)
        };
        if !word(old, self)? || !word(value, self)? {
            return Ok(None);
        }
        let place = self.lane_place(instruction)?;
        let number = self.constant(lane)?;
        let mine = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, place, number)?;
        let kind = ValueKind::Subgroup(SubgroupOp::AnyInWave, self.active);
        let ran = self.program.add_value(ValueType::Bool, kind)?;
        let taken = self.and(mine, ran)?;
        self.select(taken, value, old).map(Some)
    }
}
