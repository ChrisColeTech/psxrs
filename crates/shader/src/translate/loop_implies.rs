//! `implies` through loops and joins, for `scalar_seen`. After a loop, a block's predicate is
//! made of the loop's carried lane bits (`Carry`), which `implies` doesn't look into. A carried
//! bit can only be set where `other` is when its first value can, and its next value can given
//! that it can (induction over the turns). An OR can when both sides can, and a select of lane
//! bits when both of its values can.

use std::collections::HashSet;

use super::Translator;
use crate::model::{Error, LogicOp, ValueId, ValueKind};

/// How deep the search goes: past it, the answer is no.
const DEPTH: u32 = 16;

impl Translator<'_> {
    /// Whether `bit` can only be set where `other` is, looking through loops.
    pub(super) fn implies_through_loops(&self, bit: ValueId, other: ValueId) -> bool {
        self.carried_implies(bit, other, &mut HashSet::new(), DEPTH)
    }

    fn carried_implies(
        &self,
        bit: ValueId,
        other: ValueId,
        assumed: &mut HashSet<ValueId>,
        depth: u32,
    ) -> bool {
        if bit == other || assumed.contains(&bit) {
            return true;
        }
        let Some(depth) = depth.checked_sub(1) else {
            return false;
        };
        let holds = |id: ValueId, assumed: &mut HashSet<ValueId>| {
            self.carried_implies(id, other, assumed, depth)
        };
        match self.kind_of(bit) {
            Some(ValueKind::Logic { op, left, right }) => {
                let (left, right) = (*left, *right);
                match op {
                    LogicOp::And => holds(left, assumed) || holds(right, assumed),
                    LogicOp::Or => holds(left, assumed) && holds(right, assumed),
                    LogicOp::Xor => false,
                }
            }
            Some(ValueKind::Select {
                if_true, if_false, ..
            }) => {
                let (yes, no) = (*if_true, *if_false);
                holds(yes, assumed) && holds(no, assumed)
            }
            Some(ValueKind::Flag(false)) => true,
            Some(ValueKind::Carried) => {
                let carries = self.program.loops.iter().flat_map(|it| it.carried.iter());
                let Some(carry) = carries.into_iter().find(|it| it.variable == bit).copied() else {
                    return false;
                };
                assumed.insert(bit);
                let result = holds(carry.initial, assumed) && holds(carry.next, assumed);
                assumed.remove(&bit);
                result
            }
            _ => false,
        }
    }

    /// Whether any of `values` is computed from a loop variable (`ValueKind::Carried`).
    pub(super) fn uses_loop_variables(
        &self,
        values: impl IntoIterator<Item = ValueId>,
    ) -> Result<bool, Error> {
        let (mut open, mut seen): (Vec<_>, HashSet<_>) =
            (values.into_iter().collect(), HashSet::new());
        while let Some(id) = open.pop() {
            if !seen.insert(id) {
                continue;
            }
            let kind = &self.program.value(id)?.kind;
            if *kind == ValueKind::Carried {
                return Ok(true);
            }
            open.extend(kind.operands());
        }
        Ok(false)
    }
}
