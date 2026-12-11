//! Conditions 1 and 2 of `lanes.rs`: whether every lane that is on in EXEC made a write, and
//! EXEC has a lane.
//!
//! A write's condition is the block's predicate where it ran, and a part of it can be a
//! branch on a value the same in every lane (GTA VI's mesh programs: `s_cbranch_scc1` past
//! `GS_ALLOC_REQ` in every wave but the first). EXEC doesn't imply that part, but where the
//! followed lane's block does, it holds in every lane: so every lane that is on, which EXEC
//! puts in the rest of the condition, made the write.

use crate::model::{LogicOp, Operand, ValueId, ValueKind};
use crate::translate::Translator;
use crate::translate::registers::Slot;

/// At most this many parts of one condition are looked at.
const PARTS: usize = 64;

impl Translator<'_> {
    /// Notes that `stored`, a select a vector write just made (its value is past `before`),
    /// was made while EXEC was what it is now.
    pub(in crate::translate) fn note_exec_write(
        &mut self,
        operand: Operand,
        stored: ValueId,
        before: usize,
    ) {
        let Slot::Value(exec) = self.registers.exec else {
            return;
        };
        let fresh = stored.0 as usize >= before;
        let select = matches!(self.kind_of(stored), Some(ValueKind::Select { .. }));
        // A scalar write runs for the whole wave when any lane is on, so its select's old
        // value can be dropped wherever the current EXEC made the write too, as a vector
        // write's can. gfx10's wave-following scalars are kept by `wave_words.rs` instead.
        let trackable = matches!(operand, Operand::Vgpr(_))
            || self.binary.generation == crate::model::Generation::Gfx7;
        if trackable && fresh && select {
            self.shared.exec_writes.insert(stored, exec);
        }
    }

    /// The select `select` was written while EXEC was `exec`, which has a lane. Hardware runs
    /// a write for every lane that EXEC has on, and EXEC held then what it holds now, so each
    /// lane that is on made the write, whatever the followed lane's own predicate shows.
    pub(in crate::translate) fn wrote_under(&self, select: ValueId, exec: ValueId) -> bool {
        self.exec_has_lane(exec) && self.shared.exec_writes.get(&select) == Some(&exec)
    }

    /// EXEC `exec` has a lane: a branch on it found it not empty, it is every lane, or it holds
    /// lane 0 of the wave (`lane_zero.rs`).
    fn exec_has_lane(&self, exec: ValueId) -> bool {
        self.not_empty == Some(exec) || self.known(exec) == Some(true) || self.lane_zero_on(exec)
    }

    /// Conditions 1 and 2.
    pub(in crate::translate) fn every_lane_on_wrote(
        &self,
        exec: ValueId,
        condition: ValueId,
    ) -> bool {
        self.exec_has_lane(exec)
            && (self.implies(exec, condition) || self.parts_hold(exec, condition))
    }

    /// Every part of the AND `condition` is implied by EXEC, or is the same in every lane and
    /// implied by the block's predicate.
    fn parts_hold(&self, exec: ValueId, condition: ValueId) -> bool {
        let mut open = vec![condition];
        let mut looked = 0;
        while let Some(part) = open.pop() {
            looked += 1;
            if looked > PARTS {
                return false;
            }
            if self.implies(exec, part) {
                continue;
            }
            if let Some(ValueKind::Logic {
                op: LogicOp::And,
                left,
                right,
            }) = self.kind_of(part)
            {
                open.extend([*left, *right]);
                continue;
            }
            let alike = self.same_in_every_lane(part, None).unwrap_or(false);
            if !(alike && self.implies(self.active, part)) {
                return false;
            }
        }
        true
    }
}
