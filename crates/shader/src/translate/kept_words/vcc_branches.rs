//! `s_cbranch_vccz`/`vccnz`: the console branches where no lane's VCC bit is set, and
//! otherwise runs the block in every lane, EXEC masking the writes inside. Taking each lane's
//! own bit as its way is wrong where the lanes disagree: on the device a VCC set in 5 lanes of
//! 64 left the other 59 without the block's writes (`gpu gfx10_vccz`, shaped like GTA VI's
//! first dispatch 373d02fd). So, gfx10 only (the PS4's modules are left as they are):
//!
//! - **The same in every lane:** where the bit, as a lane that is on has it, is shown the same
//!   in every lane (`same_in_every_lane`, its memory noted), the lane's bit is the wave's.
//! - **Otherwise, a vote:** the branch's bit is "some lane of the wave has its bit"
//!   (`ValueKind::Subgroup`, `Any`), every lane taking the way the wave takes. Each lane gives
//!   its bit where it is on here (its block's predicate): a lane that is off has the bit 0 on
//!   the console only where VCC is a compare made under the EXEC that stands now (`v_cmp`
//!   writes 0 for lanes that are off), so VCC must be that (its bit implies this lane's EXEC
//!   bit), or the branch is refused by name.
//!   - A compute wave of 32 is the subgroup (`dpp.rs`); so is a mesh program's (GTA VI's
//!     fast-launch geometry programs), whose lanes are its group's threads as a compute
//!     program's are, and which the next point covers in waves of 64 too.
//!   - A pixel or vertex program takes the subgroup for its wave: which lanes share a wave is
//!     the hardware's choice, and a subgroup is one the console could have filled, its other
//!     lanes empty. One that reads other lanes is refused by name (`backend/spirv/lanes.rs`).
//!   - A compute wave of 64 is two subgroups: the halves combine their votes through shared
//!     memory between two group barriers (`AnyInWave`, `backend/spirv/wave_vote.rs`). Every
//!     thread of the group must reach them, so the group is whole waves, the dispatch can't end
//!     inside a group, and a loop around the vote must turn as often in every thread of the
//!     group (refused by name otherwise, when the loop is recorded).
//!   - Anything else is refused by name.
//!
//! The bit that results is the wave's for `wave_words.rs`.

use std::collections::HashMap;

use crate::constants::{FIELD_BRANCH, WAVE32_LANES};
use crate::model::{
    Error, Generation, Instruction, LogicOp, ShaderStage, SubgroupOp, ValueId, ValueKind, ValueType,
};
use crate::translate::Translator;

/// Lanes in a compute wave of 64.
const WAVE64_LANES: u32 = 64;
const BARRIER_LOOP: &str = "a VCC branch's vote across a wave of 64, in a loop that may turn \
                            more often in some threads";

impl Translator<'_> {
    /// The bit an `s_cbranch_vccz`/`vccnz` on `bit` (the lane's VCC bit) takes its way by.
    pub(in crate::translate) fn vcc_branch(
        &mut self,
        instruction: &Instruction,
        bit: ValueId,
    ) -> Result<ValueId, Error> {
        // VCC is a scalar register — the wave's two 32-bit mask words — so a scalar branch on
        // it is the wave's, never one lane's. The same rule as gfx10 applies to a gfx7 wave-64
        // compute program (the module's doc); other gfx7 programs are left as they are.
        let gfx7_wave64 = self.binary.generation == Generation::Gfx7
            && self.binary.stage == ShaderStage::Compute
            && self.binary.registers.wave_size == WAVE64_LANES;
        if self.binary.generation != Generation::Gfx10 && !gfx7_wave64 {
            return Ok(bit);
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
        if self.same_in_every_lane(on, None)? {
            self.note_quiet(on, instruction.offset);
            let seen = self.seen_where(bit, self.active)?;
            let branches = &mut self.registers.kept.wave.vcc_branches;
            branches.extend([Some(bit), Some(on), seen].into_iter().flatten());
            return Ok(bit);
        }
        let refuse = |this: &Self, why: &str| {
            let reason = format!("a branch on VCC that may differ between lanes: {why}");
            Err(this.error(instruction, FIELD_BRANCH, reason))
        };
        // The bit of a lane that is off: VCC with this lane's EXEC bit clear.
        // With EXEC never changed, no lane is off for its own reasons: a lane's block predicate
        // then comes from SCC branches and votes, the same in the whole wave.
        let exec = self.in_exec()?;
        let off = match self.known(exec) == Some(true) {
            true => self.flag(false)?,
            false => {
                // The last EXEC an `s_cbranch_execz` on this lane's way tested: a lane that is
                // off here left by it (its bit clear), or by one before it, which that EXEC was
                // narrowed from.
                let tested = &self.registers.kept.wave.execz_tested;
                let latest = tested.iter().rev().copied().find(|it| {
                    self.implies(self.active, *it) || self.implies_through_loops(self.active, *it)
                });
                let off_exec: Vec<ValueId> = [Some(exec), latest].into_iter().flatten().collect();
                self.without(on, &off_exec, &mut HashMap::new())?
            }
        };
        let Some(off_bit) = self.known(off) else {
            return refuse(self, "the bit of a lane that is off isn't known");
        };
        let Some(op) = self.vote_op(instruction)? else {
            return refuse(self, "no vote over the wave here");
        };
        // A pixel or vertex wave may have empty lanes, whose bit is a lane's that is off.
        let graphics = matches!(self.binary.stage, ShaderStage::Pixel | ShaderStage::Vertex);
        if graphics && off_bit {
            return self.flag(true);
        }
        let given = self.select(self.active, on, off)?;
        self.bit(ValueKind::Subgroup(op, given))
    }

    /// `bit` as a lane has it that is off here: EXEC as it stands false, and every value EXEC
    /// was given in a block whose predicate implies this one's (the lane was off there too),
    /// simplified. Other values are kept as they are.
    fn without(
        &mut self,
        bit: ValueId,
        exec: &[ValueId],
        done: &mut HashMap<ValueId, ValueId>,
    ) -> Result<ValueId, Error> {
        let writes = &self.registers.kept.wave.exec_writes;
        let given = writes.iter().filter(|(value, _)| *value == bit);
        let mut guards: Vec<ValueId> = given.map(|(_, guard)| *guard).collect();
        guards.retain(|guard| {
            *guard == self.active
                || self.implies(*guard, self.active)
                || self.implies_through_loops(*guard, self.active)
        });
        if exec.contains(&bit) || !guards.is_empty() {
            return self.flag(false);
        }
        if let Some(found) = done.get(&bit) {
            return Ok(*found);
        }
        let result = match self.kind_of(bit).cloned() {
            Some(ValueKind::Logic { op, left, right }) => {
                let (left, right) = (
                    self.without(left, exec, done)?,
                    self.without(right, exec, done)?,
                );
                match op {
                    LogicOp::And => self.and(left, right)?,
                    LogicOp::Or => self.or(left, right)?,
                    LogicOp::Xor => self.xor(left, right)?,
                }
            }
            Some(ValueKind::LogicNot { value }) => {
                let value = self.without(value, exec, done)?;
                self.not(value)?
            }
            Some(ValueKind::Select {
                condition,
                if_true,
                if_false,
            }) if self.program.value(bit)?.ty == ValueType::Bool => {
                let condition = self.without(condition, exec, done)?;
                let yes = self.without(if_true, exec, done)?;
                let no = self.without(if_false, exec, done)?;
                self.select(condition, yes, no)?
            }
            _ => bit,
        };
        done.insert(bit, result);
        Ok(result)
    }

    /// How this program votes over its wave (the module's doc), `None` where it can't.
    fn vote_op(&mut self, instruction: &Instruction) -> Result<Option<SubgroupOp>, Error> {
        let registers = &self.binary.registers;
        let threads: u32 = registers.workgroup_size.iter().product();
        let wave = registers.wave_size;
        Ok(match self.binary.stage {
            ShaderStage::Pixel | ShaderStage::Vertex => Some(SubgroupOp::Any),
            ShaderStage::Compute | ShaderStage::Mesh if wave == WAVE32_LANES => {
                self.lanes_laid_out(instruction, false)?;
                Some(SubgroupOp::Any)
            }
            ShaderStage::Compute | ShaderStage::Mesh if wave == WAVE64_LANES => {
                let ends_early = registers.dispatch.is_some_and(|it| it.ends_inside_group);
                if ends_early || !threads.is_multiple_of(WAVE64_LANES) {
                    return Ok(None);
                }
                // A gfx7 dispatch's loops diverge per invocation; a vote inside one is its
                // subgroup's (`backend/spirv/wave_vote.rs`, docs/waves/L1-GFX7.md §5).
                if !self.gfx7_dispatch() {
                    for frame in &mut self.frames {
                        frame.together = Some(BARRIER_LOOP);
                    }
                }
                Some(SubgroupOp::AnyInWave)
            }
            _ => None,
        })
    }
}
