//! Waterfall loops: the wave takes a value one lane holds (`v_readfirstlane_b32 s, v`),
//! turns on the lanes that hold the same (`v_cmpx_eq_u32 s, v`), runs the body with it as
//! a scalar, takes those lanes out of what remains (`s_andn2 r, r, exec`, `s_mov exec, r`)
//! and goes round while any lane remains (`s_cbranch_scc1`). GTA VI's pixel programs index
//! registers this way (`v_movrels_b32` with M0 from `s`).
//!
//! **The followed lane runs the body exactly once, with `s` equal to its own `v`:** it is
//! on in the turn whose first lane holds its value and in no other, and it leaves the remaining
//! mask then. So the body is translated once, `s` is the lane's `v`, and the branch back is
//! taken by no lane that ran it. EXEC and the remaining mask after the loop are the lane's
//! own (off, and out). Every other scalar the body writes holds, after the loop, what the
//! last turn's lanes left there, which this lane can't know: those registers hold nothing
//! readable after it (`Slot::Missing`).
//!
//! LLVM's own shape (`saveexec_shape`) keeps what remains in EXEC and compares into a mask:
//! GTA VI's pixel programs pick a bindless T# per lane so. A third (`first_remaining_shape`)
//! keeps it in a copy of EXEC and reads the first lane that remains with `v_readlane_b32`.

#[path = "waterfall_entry.rs"]
mod entry;

use super::Translator;
use super::registers::{Registers, Slot};
use super::waterfall_shapes::{first_remaining_shape, named, saveexec_shape};
use crate::constants::FIELD_REGISTER;
use crate::model::{Error, Instruction, Operand};

/// A recognised waterfall loop: its first instruction's byte offset, and the register that
/// holds the lanes that remain (two registers when `wide`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Waterfall {
    pub offset: usize,
    /// The byte offset of the read that gives the lane its own value.
    pub start: usize,
    /// The byte offset of the branch back.
    pub end: usize,
    pub remaining: Operand,
    pub wide: bool,
    /// A register that must hold EXEC when the loop starts.
    pub entry: Option<Operand>,
}

/// The waterfall loop from `head` to the backward branch at `latch`, when it has exactly the
/// shape above, or another (`waterfall_shapes.rs`).
pub(super) fn shape(instructions: &[Instruction], head: usize, latch: usize) -> Option<Waterfall> {
    let Some(first) = named(instructions, head, &["v_readfirstlane_b32"]) else {
        return first_remaining_shape(instructions, head, latch);
    };
    let (scalar, vector) = (first.destination, first.sources[0]);
    let (Operand::Sgpr(_) | Operand::VccLo, Operand::Vgpr(_)) = (scalar, vector) else {
        return None;
    };
    let compares = |instruction: &Instruction| {
        let pair = [instruction.sources[0], instruction.sources[1]];
        pair == [scalar, vector] || pair == [vector, scalar]
    };
    let Some(same) = named(instructions, head + 1, &["v_cmpx_eq_u32"]) else {
        return saveexec_shape(instructions, (head, latch), compares);
    };
    if !compares(same) || !matches!(scalar, Operand::Sgpr(_)) {
        return None;
    }
    let named = |index: usize, names: &[&str]| named(instructions, index, names);
    let back = named(latch, &["s_cbranch_scc1"])?;
    let restore = named(latch.checked_sub(1)?, &["s_mov_b32", "s_mov_b64"])?;
    // The scheduler may put vector moves (`v_movrels`, `v_movreld`) between the removal and
    // the restore; nothing there may write a scalar, EXEC or VCC.
    let at = (head + 2..latch.checked_sub(1)?)
        .rev()
        .find(|at| named(*at, &["s_andn2_b32", "s_andn2_b64"]).is_some())?;
    let apart = |instruction: &Instruction| {
        let vector = matches!(instruction.destination, Operand::Vgpr(_));
        vector
            && instruction.mnemonic().starts_with("v_")
            && !instruction.mnemonic().contains("cmp")
    };
    instructions[at + 1..latch - 1]
        .iter()
        .all(apart)
        .then_some(())?;
    let remove = named(at, &["s_andn2_b32", "s_andn2_b64"])?;
    let remaining = remove.destination;
    let removes = remove.sources[..2] == [remaining, Operand::ExecLo];
    let restores = restore.destination == Operand::ExecLo && restore.sources[0] == remaining;
    let wide = remove.mnemonic().ends_with("64");
    (removes && restores && matches!(remaining, Operand::Sgpr(_))).then_some(Waterfall {
        offset: first.offset,
        start: first.offset,
        end: back.offset,
        remaining,
        wide,
        entry: None,
    })
}

impl Translator<'_> {
    /// Whether this read (`v_readfirstlane_b32`, or `v_readlane_b32` of the first lane that
    /// remains) starts a waterfall loop's turn, and so reads the lane's own value.
    pub(super) fn waterfall_start(&self, instruction: &Instruction) -> bool {
        let starts = |loop_: &Waterfall| loop_.start == instruction.offset;
        self.plan.waterfalls.values().any(starts)
    }

    /// Whether this is a waterfall loop's `s_ff1` of what remains: its lane number is one the
    /// followed lane can't know, so the register holds nothing readable.
    pub(super) fn waterfall_first_remaining(&mut self, instruction: &Instruction) -> bool {
        let heads = |loop_: &Waterfall| loop_.offset == instruction.offset && loop_.entry.is_some();
        if !self.plan.waterfalls.values().any(heads) {
            return false;
        }
        let why = "the first lane that remains in a waterfall loop, which the lane can't know";
        if let Some(slot) = self.registers.slot(instruction.destination) {
            *slot = Slot::Missing(why.to_owned());
        }
        true
    }

    /// Whether the instruction at `offset` is in a waterfall loop, whose body the wave runs as
    /// often as the lanes hold different values.
    pub(super) fn in_waterfall(&self, offset: usize) -> bool {
        let inside = |loop_: &Waterfall| (loop_.offset..=loop_.end).contains(&offset);
        self.plan.waterfalls.values().any(inside)
    }

    /// The body once, the branch back left out; then the scalars it wrote are forgotten.
    pub(super) fn waterfall(
        &mut self,
        instructions: &[Instruction],
        (head, latch): (usize, usize),
        loop_: Waterfall,
    ) -> Result<(), Error> {
        // The lane must be among those that remain when the loop starts.
        if let Some(entry) = loop_.entry {
            let exec = self.registers.slot(Operand::ExecLo).cloned();
            let same = exec.is_some() && self.registers.slot(entry).cloned() == exec;
            if !same && !self.holds_exec_when_active(entry) {
                let reason = "a waterfall loop whose lanes that remain aren't EXEC at its start";
                return Err(self.error(&instructions[head], FIELD_REGISTER, reason));
            }
        }
        let mut before = self.registers.clone();
        self.run(instructions, head..latch, true)?;
        self.arrive(instructions[latch].offset)?;
        let kept = |operand: &Operand| match (loop_.remaining, operand) {
            (Operand::Sgpr(first), Operand::Sgpr(index)) => {
                *index == first || (loop_.wide && *index == first + 1)
            }
            _ => false,
        };
        for operand in Registers::names().filter(|operand| !kept(operand)) {
            if matches!(operand, Operand::Vgpr(_) | Operand::ExecLo) {
                continue;
            }
            let was = before.slot(operand).cloned();
            if let Some(slot) = self.registers.slot(operand)
                && Some(&*slot) != was.as_ref()
            {
                let why = "it holds what a waterfall loop's last lanes left";
                *slot = Slot::Missing(why.to_owned());
            }
        }
        Ok(())
    }
}
