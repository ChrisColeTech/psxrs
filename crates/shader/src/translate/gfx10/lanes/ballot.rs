//! A lane mask read as words: the lowest lane of a mask, a mask negated, the lane a number
//! picks. GTA VI's compute programs elect one lane with `s_ff1_i32_b64 i, mask; s_lshl_b64 vcc,
//! 1, i` and `s_sub_u32 s0, 0, exec_lo; s_subb_u32 s1, 0, exec_hi` (`exec & -exec`).
//!
//! The translator keeps a mask as one `Bool` per lane, so a read of it as a word is the
//! wave's **ballot**: each invocation puts its bit at its number in its subgroup and the
//! subgroup ORs them (`SubgroupOp::Or`). A wave of 32 is one subgroup, lane for invocation. A
//! wave of 64 is two (`backend/spirv/wave_vote.rs`: subgroups `2k` and `2k + 1`): the low word
//! is subgroup 0's ballot read from lane 0, the high word subgroup 1's read from lane 32.
//!
//! **What makes it exact.** The ballot covers the invocations that compute it, which are the
//! lanes of the wave (`lanes_together`: whole waves, loops that turn together). So every lane
//! whose bit is set must be one of them: a mask is read this way when its bit can only be set
//! where the block runs (`implies`), and EXEC always (`lane()`: the block's predicate and
//! EXEC). A mask that holds lanes outside the block is refused by name.
//!
//! The other direction, a 64-bit integer pair read as a mask, is `pair_lane_bit`.

use crate::constants::{
    COMPARE_LESS, COMPARE_NOT_EQUAL, FIELD_REGISTER, MASK_ALL_LANES, WAVE32_LANES,
};
use crate::model::{
    BinaryOp, Domain, Error, Generation, Instruction, Operand, ShaderStage, SubgroupOp, ValueId,
    ValueKind, ValueType,
};
use crate::translate::Translator;

const WAVE64_LANES: u32 = 64;

impl Translator<'_> {
    /// Whether a mask can be read as words in this program: gfx10 compute, whole waves of 32
    /// or 64. Elsewhere the read keeps its refusal.
    fn can_ballot(&self) -> bool {
        let wave = self.binary.registers.wave_size;
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        self.binary.generation == Generation::Gfx10
            && self.binary.stage == ShaderStage::Compute
            && [WAVE32_LANES, WAVE64_LANES].contains(&wave)
            && threads.is_multiple_of(wave)
    }

    /// The wave's two ballot words of the lanes `on` (the high word 0 in a wave of 32), with
    /// every lane of the wave computing them together.
    fn ballot_words(
        &mut self,
        instruction: &Instruction,
        on: ValueId,
    ) -> Result<[ValueId; 2], Error> {
        let alone = self.wave32();
        self.lanes_together_ending(instruction, false, alone)?;
        let (zero, one) = (self.constant(0)?, self.constant(1)?);
        // Every lane of whole waves on: the ballot is every bit, with no subgroup operation to
        // compute again (`first.rs` reads such a value at lane 0).
        let partial = self
            .binary
            .registers
            .dispatch
            .is_some_and(|d| d.ends_inside_group);
        if self.known(on) == Some(true) && !partial {
            let all = self.constant(MASK_ALL_LANES)?;
            return Ok([all, if self.wave32() { zero } else { all }]);
        }
        let place = self.subgroup_lane()?;
        let bit = self.binary(BinaryOp::ShiftLeft, one, place)?;
        let mine = self.select(on, bit, zero)?;
        let half = self.word(ValueKind::Subgroup(SubgroupOp::Or, mine))?;
        if self.wave32() {
            return Ok([half, zero]);
        }
        let low = self.word(ValueKind::Subgroup(SubgroupOp::Lane(0), half))?;
        let lane = u8::try_from(WAVE32_LANES).map_err(|_| self.untranslated(instruction))?;
        let high = self.word(ValueKind::Subgroup(SubgroupOp::Lane(lane), half))?;
        Ok([low, high])
    }

    /// The lanes a mask register holds, as the lanes that are on: EXEC is the block's lanes
    /// in EXEC; another mask must have its bits only where the block runs.
    fn ballot_on(
        &mut self,
        instruction: &Instruction,
        mask: Operand,
        bit: ValueId,
    ) -> Result<ValueId, Error> {
        if mask == Operand::ExecLo {
            return self.lane();
        }
        let everywhere = self.known(self.active) == Some(true);
        let inside = self.implies(bit, self.active)
            || self.mask_in_open_loops(bit)
            || self.mask_inside_block(bit);
        if !everywhere && !inside {
            if let Some(cut) = self.without_left_lanes(bit)? {
                return Ok(cut);
            }
            let reason = match self.frames.is_empty() {
                true => format!("{mask:?} read as an integer holds lanes outside this block"),
                // The mask's formula is the block's view: for a lane that left the loop it
                // is not shown to be 0 (the exec the loop's inner values start from is the
                // first turn's), and the ballot counts every thread of the group.
                false => format!(
                    "{mask:?} read as an integer inside a loop, and its bit is not shown to be \
                     0 for a lane that has left the loop"
                ),
            };
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        Ok(bit)
    }

    /// A register holding a lane mask, read as a word: the low word of its ballot.
    pub(in crate::translate) fn mask_as_word(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        bit: ValueId,
    ) -> Result<Option<ValueId>, Error> {
        if !self.can_ballot() {
            return Ok(None);
        }
        let on = self.ballot_on(instruction, operand, bit)?;
        Ok(Some(self.ballot_words(instruction, on)?[0]))
    }

    /// A source that no register slot holds: EXEC's high half, a wave of 64's high word of the
    /// ballot of EXEC. Any other is refused.
    pub(in crate::translate) fn unslotted(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<ValueId, Error> {
        let wave64 = self.binary.registers.wave_size == WAVE64_LANES;
        if operand == Operand::ExecHi && wave64 && self.can_ballot() {
            let on = self.lane()?;
            return Ok(self.ballot_words(instruction, on)?[1]);
        }
        let reason = format!("source {operand:?} is not translated");
        Err(self.error(instruction, crate::constants::FIELD_OPERAND, reason))
    }

    /// The high word of a wave of 64's mask pair `operand`, when the register below holds the
    /// mask: the high word of its ballot.
    pub(in crate::translate) fn ballot_high(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<Option<ValueId>, Error> {
        let low = match operand {
            Operand::Sgpr(index) if index > 0 => Operand::Sgpr(index - 1),
            Operand::VccHi => Operand::VccLo,
            _ => return Ok(None),
        };
        let wave64 = self.binary.registers.wave_size == WAVE64_LANES;
        if !wave64 || !self.can_ballot() || !self.holds_mask(low) {
            return Ok(None);
        }
        let fetched = self.fetch(instruction, low)?;
        let bit = self.scalar_seen(fetched);
        let on = self.ballot_on(instruction, low, bit)?;
        Ok(Some(self.ballot_words(instruction, on)?[1]))
    }

    /// This lane's bit of the 64-bit integer in the pair from `operand` (`low` is its low
    /// word), in a wave of 64 of a compute program: bit `place` of the low word for lanes 0 to
    /// 31, bit `place - 32` of the high word for the others. `None` when the high register
    /// holds nothing to read.
    pub(in crate::translate) fn pair_lane_bit(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        low: ValueId,
    ) -> Result<Option<ValueId>, Error> {
        let high = match operand {
            Operand::Sgpr(index) => Operand::Sgpr(index.saturating_add(1)),
            Operand::VccLo => Operand::VccHi,
            _ => return Ok(None),
        };
        let wave64 = self.binary.registers.wave_size == WAVE64_LANES;
        if !wave64 || !self.lanes_placed() || self.program.value(low)?.ty != ValueType::U32 {
            return Ok(None);
        }
        let Ok(high) = self.read(instruction, high) else {
            return Ok(None);
        };
        let place = self.lane_place(instruction)?;
        let in_low = {
            let half = self.constant(WAVE32_LANES)?;
            self.compare_values(Domain::Unsigned, COMPARE_LESS, place, half)?
        };
        let word = self.select(in_low, low, high)?;
        let shift = self.with(BinaryOp::And, place, WAVE32_LANES - 1)?;
        let shifted = self.binary(BinaryOp::ShiftRightLogical, word, shift)?;
        let one = self.with(BinaryOp::And, shifted, 1)?;
        let zero = self.constant(0)?;
        self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, one, zero)
            .map(Some)
    }
}
