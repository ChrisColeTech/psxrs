//! Operations that read another lane. The translator follows one lane, so these have a rule
//! only where every lane that could be read holds the same value.
//!
//! **What `v_readfirstlane_b32` takes, exactly.** It reads the first lane that is on in EXEC,
//! or lane 0 when none is. That can be a lane that didn't run the followed lane's block, so
//! the register is read as it is (`fetch`), never as the followed lane sees it (`read`).
//!
//! A select is what a write made under a predicate leaves: the new value where its condition
//! holds, and otherwise the old one. Its old value can be dropped only when **all** of these
//! hold:
//!
//! 1. EXEC has a lane. An `s_cbranch_execz` that wasn't taken tested this same EXEC value,
//!    with no join and no loop boundary since (`Translator::not_empty`), or EXEC is every
//!    lane. Without this, the value may come from lane 0, which is off.
//! 2. EXEC alone implies the condition, so every lane that is on made the write. The block's
//!    predicate (`active`) is the followed lane's and doesn't show this: a lane that skipped
//!    the block can be on again. A part of the condition that is the same in every lane is
//!    the exception: where `active` implies it, it holds in the whole wave
//!    (`lanes/wrote.rs`).
//! 3. For a select inside the value, `active` implies the condition too. Such a select stays
//!    in the module, which must not pick its old value for a lane that runs this code. The
//!    selects around the whole value don't need this, because they are removed from it.
//!
//! What is left must be made only of values that are the same in the whole wave.
//!
//! **Otherwise, in a wave of 32 of a compute program**, the module does what the hardware
//! does: the first subgroup invocation that is on (`ValueKind::FirstOn`, a ballot of each
//! invocation's lane bit) gives its own register (`OpGroupNonUniformShuffle`). A wave of 32 is
//! one device subgroup, lane for invocation, under the conditions `translate/dpp.rs` states
//! (`lanes_together`); an invocation that is on ran every write the lane made, so its own view
//! of the register is the lane's. **So too in a wave of 32 of a pixel program** (the lead's
//! decision, 2026-12-05): which pixels share a wave, and so which is first, is the hardware's
//! choice on the console and on the device alike, and the device subgroup's first active
//! invocation is a lane the console could have put first. A wave of 64 is two subgroups, and
//! where a vertex program's lanes sit in its wave isn't known: those stay refused, but where
//! EXEC is every lane of a compute or mesh program's wave, the first lane is its lane 0, whose
//! value is computed again from its thread number (`lanes/first.rs`).

mod ballot;
mod first;
mod lane_zero;
mod reduce;
mod uniform;
mod wrote;

use std::collections::HashSet;

use crate::constants::{FIELD_REGISTER, WAVE32_LANES, WAVE64_LANES};
use crate::model::{
    Error, Generation, Input, Instruction, ShaderStage, ValueId, ValueKind, ValueType,
};
use crate::translate::Translator;

impl Translator<'_> {
    /// Whether a value is the same in every lane that could be read: it is made only of
    /// constants, the dispatch's words, the group's and the wave's numbers, descriptors the
    /// draw works out, and selects whose old value can be dropped. Any other select counts
    /// with its condition and both of its values.
    ///
    /// A wave loads a word once, and each thread here loads it itself, so memory counts only
    /// where nothing can write it between those loads: a load from a place the same in every
    /// lane, in a program that writes no memory (`translate/unwritten_memory.rs`, which the
    /// caller's `note_quiet` holds it to). A `TableWord` is the dispatch's, read before it
    /// starts. With no `exec`, every lane could be read, and no select's old value is dropped.
    pub(in crate::translate) fn same_in_every_lane(
        &self,
        value: ValueId,
        exec: Option<ValueId>,
    ) -> Result<bool, Error> {
        let mut open = vec![value];
        let mut seen = HashSet::new();
        while let Some(id) = open.pop() {
            if !seen.insert(id) {
                continue;
            }
            let kind = &self.program.value(id)?.kind;
            match kind {
                ValueKind::Constant(_)
                | ValueKind::Flag(_)
                | ValueKind::UserData(_)
                | ValueKind::TableWord(_)
                | ValueKind::Input(Input::GroupId(_) | Input::MeshWaveInfo)
                | ValueKind::Buffer { .. }
                | ValueKind::BuiltBuffer { .. }
                | ValueKind::Image { .. }
                | ValueKind::BuiltImage { .. }
                | ValueKind::Sampler { .. }
                | ValueKind::BuiltSampler { .. }
                | ValueKind::FetchedBuffer { .. }
                | ValueKind::FetchedWord { .. } => {}
                kind if let Some(place) = self.memory_place(kind) => open.extend(place),
                // Shared memory no thread writes until the next barrier (`quiet_shared.rs`).
                ValueKind::SharedWord { dword } if self.quiet_shared() => open.push(*dword),
                // Condition 3 is the second half.
                ValueKind::Select {
                    condition, if_true, ..
                } if exec.is_some_and(|exec| {
                    self.every_lane_on_wrote(exec, *condition) || self.wrote_under(id, exec)
                }) && self.implies(self.active, *condition) =>
                {
                    open.push(*if_true);
                }
                ValueKind::Unary { .. }
                | ValueKind::Binary { .. }
                | ValueKind::Ternary { .. }
                | ValueKind::Compare { .. }
                | ValueKind::Logic { .. }
                | ValueKind::LogicNot { .. }
                | ValueKind::Select { .. } => open.extend(kind.operands()),
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    /// `v_readfirstlane_b32` of a value that is the same in every lane that could be read is
    /// that value.
    pub(in crate::translate) fn first_lane(
        &mut self,
        instruction: &Instruction,
    ) -> Result<(), Error> {
        // Whole-quad mode can turn on a lane that comes first.
        self.check_effect(instruction)?;
        // In a waterfall loop the lane runs the body when the first lane's value is its own.
        if self.waterfall_start(instruction) {
            let own = self.read(instruction, instruction.sources[0])?;
            return self.write(instruction, instruction.destination, own);
        }
        self.check_word(instruction, instruction.sources[0])?;
        let exec = self.in_exec()?;
        let mut value = self.fetch(instruction, instruction.sources[0])?;
        let mut conditions = Vec::new();
        while let ValueKind::Select {
            condition, if_true, ..
        } = self.program.value(value)?.kind
        {
            // A write made under this very EXEC needs nothing of its condition, which may
            // differ from lane to lane.
            if self.every_lane_on_wrote(exec, condition) {
                conditions.push(condition);
            } else if !self.wrote_under(value, exec) {
                break;
            }
            value = if_true;
        }
        let is_word = self.program.value(value)?.ty == ValueType::U32;
        if is_word && self.same_in_every_lane(value, Some(exec))? {
            // The conditions' parts that are the same in every lane may read memory too.
            for read in conditions.into_iter().chain([value]) {
                self.note_quiet(read, instruction.offset);
            }
            return self.write(instruction, instruction.destination, value);
        }
        let wave = self.binary.registers.wave_size;
        let pixel = self.binary.stage == ShaderStage::Pixel;
        let compute = self.binary.stage == ShaderStage::Compute;
        // In a gfx7 wave of 64 the device runs two subgroups of 32: the first on invocation's
        // value is exchanged across them (`ValueKind::FirstLaneWave`), and the group's loops
        // turn together (`lanes_together`) so every invocation meets the barriers.
        let gfx7 = self.binary.generation == Generation::Gfx7;
        if is_word && wave == WAVE64_LANES && compute && gfx7 {
            self.lanes_together(instruction, false)?;
            let own = self.read(instruction, instruction.sources[0])?;
            let on = self.lane()?;
            let value = self.word(ValueKind::FirstLaneWave(own, on))?;
            return self.write(instruction, instruction.destination, value);
        }
        if !is_word || wave != WAVE32_LANES || !(pixel || compute) {
            // Where the first lane is the wave's lane 0, its own value (`lanes/first.rs`).
            let register = self.fetch(instruction, instruction.sources[0])?;
            let first = match is_word {
                true => self.at_first_lane(register)?,
                false => None,
            };
            if let Some(first) = first {
                self.note_quiet(first, instruction.offset);
                return self.write(instruction, instruction.destination, first);
            }
            let reason = format!(
                "the value may differ between lanes ({:?}), and one lane is followed",
                self.program.value(value)?.kind
            );
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        // The first lane that is on gives its own register; in a pixel program, whichever lane
        // the device put first (the module's doc).
        // A compute module with one declares maximal reconvergence (`backend/spirv/lanes.rs`):
        // in a loop some invocations have left, those still in its turn read together, and
        // the first that is on is among them. A pixel module's loops must turn together.
        match pixel {
            true => self.lanes_together(instruction, pixel)?,
            false => self.lanes_laid_out(instruction, pixel)?,
        }
        let own = self.read(instruction, instruction.sources[0])?;
        let on = self.lane()?;
        let first = self.word(ValueKind::FirstOn(on))?;
        let value = self.shuffle(own, first)?;
        self.write(instruction, instruction.destination, value)
    }
}
