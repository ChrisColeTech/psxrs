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

use super::Translator;
use super::registers::{Registers, Slot};
use crate::model::{Error, Instruction, Operand};

/// A recognised waterfall loop: its first instruction's byte offset, and the register that
/// holds the lanes that remain (two registers when `wide`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Waterfall {
    pub offset: usize,
    /// The byte offset of the branch back.
    pub end: usize,
    pub remaining: Operand,
    pub wide: bool,
}

/// The waterfall loop from `head` to the backward branch at `latch`, when it has exactly the
/// shape above.
pub(super) fn shape(instructions: &[Instruction], head: usize, latch: usize) -> Option<Waterfall> {
    let named = |index: usize, names: &[&str]| {
        let instruction = instructions.get(index)?;
        names
            .contains(&instruction.mnemonic().as_str())
            .then_some(instruction)
    };
    let first = named(head, &["v_readfirstlane_b32"])?;
    let (scalar, vector) = (first.destination, first.sources[0]);
    let same = named(head + 1, &["v_cmpx_eq_u32"])?;
    let pair = [same.sources[0], same.sources[1]];
    let compared = pair == [scalar, vector] || pair == [vector, scalar];
    let (Operand::Sgpr(_), Operand::Vgpr(_), true) = (scalar, vector, compared) else {
        return None;
    };
    let back = named(latch, &["s_cbranch_scc1"])?;
    let restore = named(latch.checked_sub(1)?, &["s_mov_b32", "s_mov_b64"])?;
    let remove = named(latch.checked_sub(2)?, &["s_andn2_b32", "s_andn2_b64"])?;
    let remaining = remove.destination;
    let removes = remove.sources[..2] == [remaining, Operand::ExecLo];
    let restores = restore.destination == Operand::ExecLo && restore.sources[0] == remaining;
    let wide = remove.mnemonic().ends_with("64");
    (removes && restores && matches!(remaining, Operand::Sgpr(_))).then_some(Waterfall {
        offset: first.offset,
        end: back.offset,
        remaining,
        wide,
    })
}

impl Translator<'_> {
    /// Whether this `v_readfirstlane_b32` starts a waterfall loop, which reads the lane's
    /// own value.
    pub(super) fn waterfall_start(&self, instruction: &Instruction) -> bool {
        let starts = |loop_: &Waterfall| loop_.offset == instruction.offset;
        self.plan.waterfalls.values().any(starts)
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
