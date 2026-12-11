//! A word that a write under a predicate replaced with a value of another type. GTA VI's
//! switches reuse the selector's SGPR to save EXEC on one arm (`s_cmp_eq_u32 2, s0`, then on
//! that arm `s_and_saveexec_b32 s0, vcc_lo`) and compare the selector on another arm
//! (`s_cmp_gt_u32 s0, 1`, whose arm may save EXEC there again). A select needs one type, so the
//! register holds the new value alone (`access.rs` `write`); the word it replaced is kept here
//! with the write's predicate, and with the predicate of each later write of a mask over it.
//!
//! An integer read gets the word back when its block can't run in a wave that ran any of those
//! writes' blocks: for each, a part of the read's block predicate is the complement of a part
//! of the write's, and that part is the wave's, not the lane's. Either it is the bit an
//! `s_cbranch_scc0/1` took its way by (`flow.rs` `taken`: SCC is one bit for the wave, so the
//! wave went one way there; a lane whose copy of the bit differs from the hardware's is already
//! on the other way of that branch, which nothing here adds), or it is the same in every lane
//! of the wave (`same_in_every_lane`, with no EXEC: no select's old value is dropped, and its
//! memory reads are noted as `first_lane`'s are). Each wave then runs at most one of the two
//! blocks after that one decision, so the register still holds the word in every wave that
//! reaches the read. A loop whose body changes the register's type starts the register empty
//! each turn (`carry.rs`), so no turn's write is taken for another's. The scalar unit writes
//! for the whole wave whenever any lane runs a block, so predicates that differ between lanes
//! (EXEC, VCCZ) prove nothing here.

use super::Translator;
use super::access::transient;
use crate::constants::FIELD_REGISTER;
use crate::model::{Error, Generation, Instruction, Operand, ValueId, ValueType};

/// The word `operand` held before masks replaced it: the register now holds `value`, written
/// under the predicates `guards`.
#[derive(Clone, Debug, PartialEq)]
struct KeptWord {
    operand: Operand,
    value: ValueId,
    guards: Vec<ValueId>,
    word: ValueId,
}

/// The register file's part of this: each register's kept word, and the SCC bits branches
/// have taken their way by (the wave's on the hardware: `flow.rs` `taken`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct KeptWords {
    words: Vec<KeptWord>,
    /// The words the high registers of mask pairs held (`high_words.rs`).
    highs: Vec<KeptWord>,
    /// The masks a word replaced (`kept_masks.rs`).
    pub masks: Vec<kept_masks::KeptMask>,
    pub scc_branches: Vec<ValueId>,
    /// Scalar words the wave may hold another value of (`wave_words.rs`).
    pub wave: wave_state::WaveWords,
}

mod high_words;
mod kept_masks;
mod vcc_branches;
mod wave_follow;
mod wave_state;
mod wave_words;

impl Translator<'_> {
    /// `id` (what `fetched`, the register's value, shows this block) as a word: a lane mask is
    /// refused, unless the register keeps the word a write replaced and this block excludes it.
    pub(super) fn as_word(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        (fetched, id): (ValueId, ValueId),
    ) -> Result<ValueId, Error> {
        if self.program.value(id)?.ty != ValueType::Bool {
            return Ok(id);
        }
        if let Some((word, quiet)) = self.kept_for(operand, fetched)? {
            for part in quiet {
                self.note_quiet(part, instruction.offset);
            }
            return Ok(word);
        }
        // A gfx7 wave-64 compute program's scalar op reads VCC as the 32-bit integer mask the
        // register holds on the console, collected from each lane's bit (`vcc_word.rs`).
        if let Some(word) = self.vcc_word(instruction, operand, id)? {
            return Ok(word);
        }
        // A compute program's mask is the wave's ballot (`gfx10/lanes/ballot.rs`).
        if let Some(word) = self.mask_as_word(instruction, operand, id)? {
            return Ok(word);
        }
        let reason = format!("reads {operand:?} as an integer, but it holds a lane mask");
        Err(self.error(instruction, FIELD_REGISTER, reason))
    }

    /// Records what a write of `value` under `guard` over `old` leaves `operand` keeping, once
    /// it `stored` the register's new value: the word a mask replaced, or the word kept under
    /// a mask that a mask now selects over. Any other write drops the record.
    pub(super) fn keep_word(
        &mut self,
        operand: Operand,
        old: Option<ValueId>,
        (value, stored, guard): (ValueId, ValueId, ValueId),
    ) -> Result<(), Error> {
        self.drop_high(operand);
        let words = &mut self.registers.kept.words;
        let index = words.iter().position(|it| it.operand == operand);
        let earlier = index.map(|index| words.swap_remove(index));
        let Some(old) = old else {
            return Ok(());
        };
        let bool = |ty: ValueType| ty == ValueType::Bool;
        let (old_ty, ty) = (self.program.value(old)?.ty, self.program.value(value)?.ty);
        let kept = match earlier {
            _ if !bool(old_ty) && bool(ty) && stored == value => Some(KeptWord {
                operand,
                value,
                guards: vec![guard],
                word: old,
            }),
            Some(mut kept) if bool(old_ty) && bool(ty) && kept.value == old => {
                kept.value = stored;
                kept.guards.push(guard);
                Some(kept)
            }
            _ => None,
        };
        self.registers.kept.words.extend(kept);
        Ok(())
    }

    /// Whether `operand` holds a word here (its kept word) though its value is `value`, a mask.
    pub(super) fn keeps_word(&self, operand: Operand, value: ValueId) -> bool {
        self.kept_for(operand, value)
            .is_ok_and(|kept| kept.is_some())
    }

    /// The word kept for `operand`, when the register still holds `value`, the word is one,
    /// and this block can't run in a wave that ran any of the writes; with the parts of this
    /// block's predicate whose proof read memory (`note_quiet`). gfx10 only.
    fn kept_for(
        &self,
        operand: Operand,
        value: ValueId,
    ) -> Result<Option<(ValueId, Vec<ValueId>)>, Error> {
        if self.binary.generation != Generation::Gfx10 {
            return Ok(None);
        }
        let mut kept = self.registers.kept.words.iter();
        let Some(kept) = kept.find(|it| it.operand == operand && it.value == value) else {
            return Ok(None);
        };
        let word = self.program.value(kept.word)?;
        if word.ty == ValueType::Bool || transient(&word.kind) {
            return Ok(None);
        }
        let mut quiet = Vec::new();
        for guard in &kept.guards {
            match self.excluded(*guard)? {
                Some(Some(part)) => quiet.push(part),
                Some(None) => {}
                None => return Ok(None),
            }
        }
        Ok(Some((kept.word, quiet)))
    }

    /// Whether this block can't run in a wave that ran a block under `guard`: `Some`, with the
    /// part of this block's predicate that proves it when that proof read memory.
    fn excluded(&self, guard: ValueId) -> Result<Option<Option<ValueId>>, Error> {
        let writes = self.parts(guard);
        for part in self.parts(self.active) {
            let others: Vec<_> = writes
                .iter()
                .filter(|it| self.complementary(part, **it))
                .collect();
            // The branch's bit is either side, or the complement of one.
            let decides =
                |bit: ValueId, side: ValueId| bit == side || self.complementary(bit, side);
            let sides = || std::iter::once(part).chain(others.iter().map(|it| **it));
            let branched = |bit: &ValueId| sides().any(|side| decides(*bit, side));
            if others.is_empty() {
                continue;
            } else if self.registers.kept.scc_branches.iter().any(branched) {
                return Ok(Some(None));
            } else if self.same_in_every_lane(part, None)? {
                return Ok(Some(Some(part)));
            }
        }
        Ok(None)
    }

    /// The sides of nested ANDs.
    fn parts(&self, id: ValueId) -> Vec<ValueId> {
        let (mut open, mut parts) = (vec![id], Vec::new());
        while let Some(id) = open.pop() {
            match self.conjunction(id) {
                Some(sides) => open.extend(sides),
                None => parts.push(id),
            }
        }
        parts
    }
}
