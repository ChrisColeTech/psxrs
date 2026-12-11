//! Whether a mask's lanes all run the block that reads it as an integer (`ballot.rs`): the
//! ballot is made by the invocations that reach it, so a lane whose bit is set must reach it.
//!
//! A lane runs a block when every conjunct of the block's predicate holds for it. A conjunct
//! the same in every lane of a wave (a vote, `Subgroup(Any | AnyInWave)`, SCC, the dispatch's
//! words) holds for all of a wave or none, and a wave that runs none makes no ballot. A
//! conjunct that differs between lanes (the lane's EXEC bit that an `s_cbranch_execz` left it
//! through) must be implied by the mask's bit, with both read as ANDs of atoms, whatever the
//! order they were joined in: `(a AND b) AND m` and `a AND (b AND m)` are one mask. GTA VI's
//! compaction code counts a mask's lanes below its own (`v_mbcnt_lo/hi_u32_b32`) over a mask
//! that is its EXEC, written the second way where EXEC was made the first.

use std::collections::HashSet;

use crate::model::{LogicOp, SubgroupOp, ValueId, ValueKind};
use crate::translate::Translator;
use crate::translate::truth_table::Tables;

/// At most this many parts of one predicate are looked at.
const PARTS: usize = 64;
/// How many loops deep a header predicate is followed.
const DEPTH: u32 = 8;

impl Translator<'_> {
    /// The atoms of the AND `id`, or `None` past the limit.
    fn atoms(&self, id: ValueId) -> Option<HashSet<ValueId>> {
        let mut open = vec![id];
        let mut atoms = HashSet::new();
        let mut looked = 0;
        while let Some(part) = open.pop() {
            looked += 1;
            if looked > PARTS {
                return None;
            }
            match self.kind_of(part) {
                Some(ValueKind::Logic {
                    op: LogicOp::And,
                    left,
                    right,
                }) => open.extend([*left, *right]),
                _ => {
                    atoms.insert(part);
                }
            }
        }
        Some(atoms)
    }

    /// Whether every lane of a wave whose bit `bit` is set runs the block: each conjunct of
    /// the predicate is the same in every lane of a wave, or is implied by `bit`.
    pub(super) fn mask_inside_block(&self, bit: ValueId) -> bool {
        let Some(block) = self.atoms(self.active) else {
            return false;
        };
        let mut tables = Tables::with_selects();
        let Some(mine) = self.table(bit, &mut tables) else {
            return false;
        };
        block.iter().all(|part| {
            // A block after a loop is reached by the lanes that arrived at it: a loop's
            // predicate at its header stands for the predicate it arrived with.
            let reached = match self.kind_of(*part) {
                Some(ValueKind::Carried) => self.entered(*part).unwrap_or(*part),
                _ => *part,
            };
            let implied = self
                .table(reached, &mut tables)
                .is_some_and(|other| Tables::implies(&mine, &other));
            implied || self.uniform_part(*part, DEPTH)
        })
    }

    /// Whether every lane whose bit `bit` is set is still in every open loop, which is all a
    /// ballot needs of it: the module computes a value in every invocation that reaches it, and
    /// only a loop (not a predicate) makes an invocation not reach (`backend/spirv/lanes.rs`:
    /// values are emitted outside any branch). Outside every loop that is always so. Each
    /// lane's bit is exact: a compare's is its outcome AND the lane's EXEC (`compare.rs`),
    /// and a scalar write the wave ran is the new value in every lane (`scalar_seen`), whatever
    /// narrower block reads it.
    pub(super) fn mask_in_open_loops(&self, bit: ValueId) -> bool {
        if self.frames.is_empty() {
            return true;
        }
        let mut tables = Tables::with_selects();
        let Some(mine) = self.table(bit, &mut tables) else {
            return false;
        };
        let mut headers = Vec::new();
        for frame in &self.frames {
            let Some(header) = self.table(frame.entered.0, &mut tables) else {
                return false;
            };
            headers.push((frame.entered.0, header));
        }
        let free = tables.free_bits();
        headers.iter().all(|(variable, header)| {
            // A free bit that can only be set where the header's predicate is (a loop's
            // variable, `loop_implies.rs`) is never set where it isn't: those assignments
            // can't happen.
            let mut possible = mine;
            for (id, set) in &free {
                if self.implies_through_loops(*id, *variable) {
                    for (word, bits) in possible.iter_mut().zip(set.iter().zip(header)) {
                        *word &= !(bits.0 & !bits.1);
                    }
                }
            }
            Tables::implies(&possible, header)
        })
    }

    /// `part` is the same in every lane of a wave. A loop's predicate at its header (which a
    /// block after the loop still has: `loop_implies.rs`) is the predicate its lanes arrived
    /// with, so it is the same where that is.
    fn uniform_part(&self, part: ValueId, depth: u32) -> bool {
        match self.kind_of(part) {
            Some(ValueKind::Flag(_)) => true,
            Some(ValueKind::Subgroup(SubgroupOp::Any | SubgroupOp::AnyInWave, _)) => true,
            Some(ValueKind::Carried) => {
                let Some(depth) = depth.checked_sub(1) else {
                    return false;
                };
                let Some(initial) = self.entered(part) else {
                    return false;
                };
                let Some(atoms) = self.atoms(initial) else {
                    return false;
                };
                atoms.iter().all(|atom| self.uniform_part(*atom, depth))
            }
            _ => self.same_in_every_lane(part, None).unwrap_or(false),
        }
    }
}
