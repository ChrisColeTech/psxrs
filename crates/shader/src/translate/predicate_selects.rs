//! A lane bit ANDed with the condition of a select inside it: where the AND holds, the
//! condition does, so the select is its first arm. GTA VI's pixel programs branch on an SCC
//! that is either a later instruction's (lanes that ran it) or an earlier one's (lanes that
//! didn't), ANDed with "ran it"; the earlier SCC then counts for no lane, and need not be
//! computed (it is the wave's quads, which no lane can compute: `quad_mask.rs`).

use super::Translator;
use crate::model::{Error, Generation, LogicOp, ValueId, ValueKind};

/// How deep into `held`'s ANDs a condition is looked for. `implies` has no bound, and every
/// AND asks this, so a deep chain of shared ANDs would cost time doubling with its depth.
const DEPTH: u32 = 4;

impl Translator<'_> {
    /// Whether `held` is `condition`, or an AND (to `depth` levels) with it on one side.
    fn holds_within(&self, held: ValueId, condition: ValueId, depth: u32) -> bool {
        let within = |parts: [ValueId; 2]| {
            depth > 0
                && parts
                    .iter()
                    .any(|it| self.holds_within(*it, condition, depth - 1))
        };
        let parts = match self.kind_of(held) {
            Some(ValueKind::Logic {
                op: LogicOp::And,
                left,
                right,
            }) => Some([*left, *right]),
            _ => None,
        };
        held == condition || parts.is_some_and(within)
    }

    /// `bit` as lanes where `held` is set see it, when that differs: a select whose condition
    /// `held` implies is its first arm, also under a NOT; `None` when nothing changes.
    pub(super) fn seen_where(
        &mut self,
        bit: ValueId,
        held: ValueId,
    ) -> Result<Option<ValueId>, Error> {
        // gfx7's modules keep their predicates as they were (the PS4 fingerprint).
        if self.binary.generation != Generation::Gfx10 {
            return Ok(None);
        }
        let arm = |this: &Self, id: ValueId| match this.kind_of(id) {
            Some(ValueKind::Select {
                condition, if_true, ..
            }) if this.holds_within(held, *condition, DEPTH) => Some(*if_true),
            _ => None,
        };
        if let Some(chosen) = arm(self, bit) {
            return Ok(Some(chosen));
        }
        let inverted = match self.kind_of(bit) {
            Some(ValueKind::LogicNot { value }) => arm(self, *value),
            _ => None,
        };
        inverted.map(|chosen| self.not(chosen)).transpose()
    }
}
