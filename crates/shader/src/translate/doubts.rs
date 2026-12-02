//! What whole-quad mode leaves unknown. `s_wqm_b64` turns on every lane of a quad that has a
//! lane on. A lane whose own bit is off can be turned back on by its neighbours, and the one
//! lane that is followed here can't see them. Its bit stays off, so the module skips what the
//! hardware does there. That can only matter to a lane of a real pixel if it is on again later.
//!
//! **A doubt is a lane bit that something is only right with:** where the bit is off, the
//! hardware may have something else. `s_wqm_b64` adds its source's bit, unless that is known
//! to be on. Doubts are kept for the block's predicate, and for each register's writes:
//!
//! - `skipped`: where the bit is off, the hardware may have made a write the module skipped;
//! - `value`: where the bit is off, what was written may differ (only for lane bits, and for
//!   words selected by one).
//!
//! A read goes through a register's writes, newest first, up to one that every lane of the
//! reader made. The doubts on the way that the reader's own predicate doesn't imply count. A
//! lane bit passes them on to what it makes. A word's read is refused.
//!
//! - **An AND with a bit that has no doubts drops those that this bit implies:** where a doubt
//!   is off, that bit is off too, and so is the result. Only one side can be without doubts,
//!   or be used this way: two bits that depend on each other show nothing.
//! - **A branch on a bit in doubt** gives its doubts to both of its ways. Where they join
//!   again, and the predicate is the one from before the branch, they go.
//! - **An export, a discard or a store** whose predicate is in doubt is refused, because the
//!   hardware may do it for a lane that the module leaves out. So is a loop that leaves a new
//!   doubt behind, because the next turn would have to carry it.

use std::collections::BTreeMap;

use super::Translator;
use super::doubt_flow::Fork;
use super::registers::Slot;
use crate::constants::{FIELD_REGISTER, QUAD_DOUBT};
use crate::model::{Error, Instruction, Operand, ValueId};

/// One write to a register, made under `guard`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Layer {
    guard: ValueId,
    skipped: Vec<ValueId>,
    value: Vec<ValueId>,
}

impl Layer {
    pub fn certain(&self) -> bool {
        self.skipped.is_empty() && self.value.is_empty()
    }
}

#[derive(Clone, Default)]
pub(super) struct Doubts {
    /// The doubts of the block's predicate.
    pub active: Vec<ValueId>,
    /// The doubts of the branch edges on their way to each target.
    pub edges: BTreeMap<usize, Vec<ValueId>>,
    pub forks: Vec<Fork>,
    /// The doubts of the lane bits that this instruction has read.
    pub read: Vec<ValueId>,
    /// Whether it read a word that a lane that was off may hold another value of: it dropped
    /// an old value for its own lane, or the register has had a write in doubt.
    pub inexact: bool,
    /// Each register's writes, oldest first, since the last one that every lane made. A
    /// register with no doubt has none.
    pub layers: Vec<(Operand, Vec<Layer>)>,
}

pub(super) fn join(into: &mut Vec<ValueId>, from: &[ValueId]) {
    for id in from {
        if !into.contains(id) {
            into.push(*id);
        }
    }
}

impl Translator<'_> {
    /// The doubts that a read of `operand` here has.
    pub(super) fn in_doubt(&self, operand: Operand) -> Vec<ValueId> {
        let mut found = self.all_doubts(operand);
        found.retain(|bit| !self.implied(operand, *bit));
        found
    }

    /// The same, before what the reader's predicate implies is taken out. The predicate may
    /// come from a branch on this register, so it can't rule out the register's own doubts.
    fn all_doubts(&self, operand: Operand) -> Vec<ValueId> {
        let mut found = Vec::new();
        let layers = self.doubts.layers.iter().find(|entry| entry.0 == operand);
        for layer in layers.iter().flat_map(|entry| entry.1.iter().rev()) {
            join(&mut found, &layer.value);
            if self.implied(operand, layer.guard) {
                break;
            }
            join(&mut found, &layer.skipped);
        }
        found
    }

    /// Refuses a word that may not be what the hardware reads.
    pub(super) fn check_word(
        &self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<(), Error> {
        if self.in_doubt(operand).is_empty() {
            return Ok(());
        }
        let reason = format!("reads {operand:?}, {QUAD_DOUBT}");
        Err(self.error(instruction, FIELD_REGISTER, reason))
    }

    /// The lanes in doubt of a vector effect or write: EXEC's doubts, or, when it has none,
    /// the block's that EXEC doesn't imply. A lane where such a doubt is off is off in EXEC on
    /// the hardware too. The block's predicate can't rule its own doubts out.
    fn lanes_in_doubt(&self) -> Vec<ValueId> {
        let exec = self.all_doubts(Operand::ExecLo);
        if !exec.is_empty() {
            let mut all = self.doubts.active.clone();
            join(&mut all, &exec);
            return all;
        }
        let mut active = self.doubts.active.clone();
        if let Slot::Value(exec) = self.registers.exec {
            active.retain(|bit| !self.covers(exec, *bit));
        }
        active
    }

    /// Refuses an effect that the hardware may have for a lane that is off here.
    pub(super) fn check_effect(&self, instruction: &Instruction) -> Result<(), Error> {
        if self.lanes_in_doubt().is_empty() {
            return Ok(());
        }
        Err(self.error(
            instruction,
            FIELD_REGISTER,
            format!("its lanes, {QUAD_DOUBT}"),
        ))
    }

    /// Records a write under `guard`, which is what `write` made its select with. `replaced`
    /// says there was no old value to keep, so the module has the new one for every lane. If
    /// its sources are exact, that is what the hardware wrote, wherever it did. A lane that
    /// the hardware didn't write then has no value to compare with. If they aren't, a lane
    /// that was off may have had other ones, so its write stays in doubt.
    pub(super) fn record_write(&mut self, operand: Operand, guard: ValueId, replaced: bool) {
        let mut skipped = match operand {
            Operand::Vgpr(_) => self.lanes_in_doubt(),
            _ => self.doubts.active.clone(),
        };
        if replaced && !self.doubts.inexact {
            skipped.clear();
        }
        let mut value = Vec::new();
        join(&mut value, &self.doubts.read);
        value.retain(|bit| !self.implied(operand, *bit));
        // A scalar write is the whole wave's on the hardware. The lanes elsewhere keep the old
        // bit here only as the translator's approximation of a branch over a block, which
        // this rule doesn't change. Their doubt is the predicate's.
        let vector = matches!(operand, Operand::Vgpr(_));
        let all = replaced || !vector || self.known(guard) == Some(true);
        let layer = Layer {
            guard,
            skipped,
            value,
        };
        let certain = layer.certain();
        let mut layers = self.doubts.layers.iter();
        match layers.position(|entry| entry.0 == operand) {
            Some(index) if all && certain => drop(self.doubts.layers.swap_remove(index)),
            Some(index) if all => self.doubts.layers[index].1 = vec![layer],
            Some(index) => self.doubts.layers[index].1.push(layer),
            None if certain => {}
            None => self.doubts.layers.push((operand, vec![layer])),
        }
    }

    /// Whether a register has had a write in doubt since every lane last wrote it.
    pub(super) fn has_layers(&self, operand: Operand) -> bool {
        self.doubts.layers.iter().any(|entry| entry.0 == operand)
    }

    /// Starts an instruction: it has read nothing yet.
    pub(super) fn start_reads(&mut self) {
        self.doubts.read.clear();
        self.doubts.inexact = false;
    }

    pub(super) fn forget_doubts(&mut self, operand: Operand) {
        self.doubts.layers.retain(|entry| entry.0 != operand);
    }

    /// What the last bit read gave the instruction, and forgets it.
    pub(super) fn take_doubts(&mut self) -> Vec<ValueId> {
        std::mem::take(&mut self.doubts.read)
    }
}
