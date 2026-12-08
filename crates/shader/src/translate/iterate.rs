//! Loops. The body of a loop is if-converted like the rest of the program and becomes one
//! IR loop that runs at least once: `active` at the header is a loop variable that starts as
//! the predicate the lane arrives with and continues as the predicate of the backward
//! branches. A lane that leaves (a branch past the end, or EXEC cleared) has `active` false
//! for the rest of that iteration, so its registers keep their values and the loop ends; what
//! the body computed in that last iteration is what the code after the loop reads.
//!
//! A register the body changes is a loop variable too. Which registers those are is found
//! by translating the body, comparing the register file with the one at the header, and
//! translating again with the changed registers carried, until none is left over.

mod single_exit;
mod snapshot;

use std::ops::Range;

use super::Translator;
use super::access::transient;
use super::registers::Slot;
use crate::constants::{
    FIELD_BRANCH, LOOP_MANY_EXITS, LOOP_PASS_LIMIT, LOOP_UNSETTLED, QUAD_DOUBT_LOOP,
};
use crate::model::{Error, Instruction, Loop, Operand, SubgroupOp, ValueId, ValueKind};

/// A loop being translated: its header's byte offset and the predicate under which the lane
/// goes round again, the OR of the backward branches met so far.
pub(super) struct Frame {
    pub header: usize,
    pub again: ValueId,
    /// The lane's predicate at the header (a loop variable) and the one it arrived with.
    pub entered: (ValueId, ValueId),
    /// Why every thread of the group must turn the loop as often, if it must: the body has a
    /// group barrier (`shared.rs`) or reads another lane (`dpp.rs`).
    pub together: Option<&'static str>,
    /// Every reason the loop must turn together is a vote or a read of another lane, which a
    /// loop that turns until no thread of the group wants another turn serves
    /// (`group_again`); a group barrier is not (some thread would reach it that didn't).
    pub by_votes: bool,
}

impl Translator<'_> {
    /// Translates the instructions in `range`. `inside` says the range is a loop's body, whose
    /// first instruction is the header of the loop already open.
    pub(super) fn run(
        &mut self,
        instructions: &[Instruction],
        range: Range<usize>,
        inside: bool,
    ) -> Result<(), Error> {
        let mut index = range.start;
        while index < range.end {
            match self.plan.latches.get(&index).copied() {
                Some(latch) if !(inside && index == range.start) => {
                    match self.plan.waterfalls.get(&index).copied() {
                        Some(loop_) => self.waterfall(instructions, (index, latch), loop_)?,
                        None => self.iterate(instructions, index, latch)?,
                    }
                    index = latch + 1;
                }
                _ => {
                    let instruction = &instructions[index];
                    self.arrive(instruction.offset)?;
                    if self.mask_halves(instructions, index, range.end)? {
                        index += 2;
                        continue;
                    }
                    if let Some(next) = self.wave_or(instructions, index, range.end)? {
                        index = next;
                        continue;
                    }
                    self.start_reads();
                    let before = self.position();
                    self.instruction(instruction, index + 1 == instructions.len())?;
                    self.order_load(instruction, before)?;
                    index += 1;
                }
            }
        }
        Ok(())
    }

    fn iterate(
        &mut self,
        instructions: &[Instruction],
        head: usize,
        latch: usize,
    ) -> Result<(), Error> {
        let header = &instructions[head];
        self.arrive(header.offset)?;
        if !self.reachable() {
            return Ok(());
        }
        let (arrived, edges_before) = (self.active, self.pending.clone()); // The registers the body changes: those carried round, and those with nothing to
        // carry (undefined before the loop, consumed by interpolation, or changing type).
        let (mut carried, mut fresh): (Vec<Operand>, Vec<Operand>) = (Vec::new(), Vec::new());
        for _ in 0..LOOP_PASS_LIMIT {
            // A variable's first value is defined before the loop.
            for key in &carried {
                if let Some(Slot::Entry(kind)) = self.registers.slot(*key).cloned() {
                    let id = self.word(kind)?;
                    if let Some(slot) = self.registers.slot(*key) {
                        *slot = Slot::Value(id);
                    }
                }
            }
            let snapshot = self.snapshot();
            let changed = self.pass(instructions, head..latch + 1, &carried, &fresh)?;
            // What the end of a turn left in shared memory meets the start of the next.
            if changed.is_empty() && self.shared.unsettled {
                self.restore(snapshot);
                continue;
            }
            if changed.is_empty() {
                if self.new_doubts(&snapshot.doubts) {
                    return Err(self.error(header, FIELD_BRANCH, QUAD_DOUBT_LOOP));
                }
                let one_way_out = self.join_single_exit(arrived, &edges_before);
                // A thread that is done goes on turning, so the predicate its exits make at the
                // last turn is not its own: only the one exit's `arrived` is.
                let grouped = self.program.loops.last().is_some_and(|last| {
                    let kind = self.kind_of(last.again);
                    matches!(kind, Some(ValueKind::Subgroup(SubgroupOp::AnyInGroup, _)))
                });
                if grouped && !one_way_out {
                    return Err(self.error(header, FIELD_BRANCH, LOOP_MANY_EXITS));
                }
                return Ok(());
            }
            self.restore(snapshot);
            for (key, retyped) in changed {
                let keeps = match self.registers.slot(key).cloned() {
                    Some(Slot::Value(id)) => !transient(&self.program.value(id)?.kind),
                    Some(Slot::Entry(kind)) => !transient(&kind),
                    _ => false,
                };
                carried.retain(|other| *other != key);
                if keeps && !retyped {
                    carried.push(key);
                } else {
                    fresh.push(key);
                }
            }
        }
        Err(self.error(header, FIELD_BRANCH, LOOP_UNSETTLED))
    }

    /// Translates the body once and returns the registers it changed that were not expected
    /// to change (with `true` for a variable whose type changed). When there is none, the
    /// loop is complete and recorded.
    fn pass(
        &mut self,
        instructions: &[Instruction],
        body: Range<usize>,
        carried: &[Operand],
        fresh: &[Operand],
    ) -> Result<Vec<(Operand, bool)>, Error> {
        let opened = self.open(carried, fresh)?;
        let again = self.flag(false)?;
        let header = &instructions[body.start];
        self.frames.push(Frame {
            header: header.offset,
            again,
            entered: opened.active(),
            together: None,
            by_votes: true,
        });
        // The header and the end of the loop are joins.
        self.not_empty = None;
        self.new_stretch();
        self.shared.enter_loop(header.offset);
        let ran = self.run(instructions, body, true);
        self.not_empty = None;
        self.new_stretch();
        self.shared.leave_loop(header.offset);
        let frame = self.frames.pop();
        let together = frame.as_ref().and_then(|frame| frame.together);
        let by_votes = frame.as_ref().is_some_and(|frame| frame.by_votes);
        let again = frame.map_or(again, |frame| frame.again);
        ran?;
        let groupable = together.is_some() && by_votes;
        let changed = self.close(opened, again, (carried, fresh), groupable)?;
        let recorded = self.program.loops.last().cloned();
        // The scalars are checked against the thread's own `again`, not the group's.
        if let (true, Some(recorded)) = (changed.is_empty(), &recorded) {
            self.check_wave_loop(
                header,
                &Loop {
                    again,
                    ..recorded.clone()
                },
            )?;
        }
        if let (true, Some(reason)) = (changed.is_empty(), together) {
            let repeats = recorded.map_or(again, |recorded| recorded.again);
            self.check_loop_together(header, repeats, reason)?;
        }
        Ok(changed)
    }
}
