//! `implies` through loops and joins, for `scalar_seen`. After a loop, a block's predicate is
//! made of the loop's carried lane bits (`Carry`), which `implies` doesn't look into. A carried
//! bit can only be set where `other` is when its first value can, and its next value can given
//! that it can (induction over the turns). An OR can when both sides can, and a select of lane
//! bits when both of its values can.
//!
//! The loop's own predicate at its header needs only its first value: a later turn starts
//! where the last one went round again, which a lane does only from inside the body, and
//! nothing enters the body but through the header (`loops.rs` refuses side entries). So the
//! lane was on at the header in every turn, and in the first it was where it arrived from.
//! That is what lets a scalar written just before a loop show inside it (`scalar_seen`).

use std::collections::HashSet;

use super::Translator;
use crate::model::{Error, LogicOp, SubgroupOp, ValueId, ValueKind};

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
        // A lane with `x` is a lane of a subgroup in which some lane has it.
        if let Some(ValueKind::Subgroup(SubgroupOp::Any, x)) = self.kind_of(other) {
            return self.carried_implies(bit, *x, assumed, depth);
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
                // A loop's own predicate at its header holds only where the lane arrived.
                if let Some(initial) = self.entered(bit) {
                    return holds(initial, assumed);
                }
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

    /// The predicate the lane arrived at a loop with, when `bit` is that loop's predicate at
    /// its header (an open loop's, or the first variable of a recorded one).
    pub(super) fn entered(&self, bit: ValueId) -> Option<ValueId> {
        let open = self.frames.iter().map(|frame| frame.entered);
        let recorded = (self.program.loops.iter())
            .filter_map(|it| it.carried.first())
            .map(|carry| (carry.variable, carry.initial));
        let mut all = open.chain(recorded);
        all.find(|(variable, _)| *variable == bit)
            .map(|(_, initial)| initial)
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
