//! Whether the lanes that remain at a waterfall loop's start are EXEC for the followed lane.
//!
//! The loop is translated under the block's `active` predicate: a lane the block doesn't run
//! never runs the body. A mask copied (`s_mov_b32 r, exec_lo`) in a block the code reaches past
//! an `s_cbranch_execz` is, after the join, a select of EXEC where the block ran and the old
//! word where it didn't. For a lane the block runs, that select is EXEC.

use super::{Slot, Translator};
use crate::model::{LogicOp, Operand, ValueId, ValueKind, ValueType};

/// How many selects deep the search goes, and how many conjuncts it looks through.
const DEPTH: usize = 4;
const PARTS: usize = 16;

impl Translator<'_> {
    /// Whether register `entry` holds the lane's bit of EXEC wherever the block is active.
    pub(super) fn holds_exec_when_active(&mut self, entry: Operand) -> bool {
        let (Some(Slot::Value(remaining)), Some(Slot::Value(exec))) = (
            self.registers.slot(entry).cloned(),
            self.registers.slot(Operand::ExecLo).cloned(),
        ) else {
            return false;
        };
        self.same_when_active(remaining, exec, DEPTH)
    }

    /// `value` is `exec` for every lane the block runs: it is, or it is a select whose
    /// condition the block's predicate implies and whose chosen arm is.
    fn same_when_active(&self, value: ValueId, exec: ValueId, depth: usize) -> bool {
        if value == exec {
            return true;
        }
        let Some(found) = self.program.values.get(value.0 as usize) else {
            return false;
        };
        let ValueKind::Select {
            condition, if_true, ..
        } = found.kind
        else {
            return false;
        };
        found.ty == ValueType::Bool
            && depth > 0
            && self.active_implies(condition)
            && self.same_when_active(if_true, exec, depth - 1)
    }

    /// The block's predicate is `condition`, or a conjunction with it as a part.
    fn active_implies(&self, condition: ValueId) -> bool {
        let mut parts = vec![self.active];
        while let Some(part) = parts.pop() {
            if part == condition {
                return true;
            }
            let found = self.program.values.get(part.0 as usize).map(|v| &v.kind);
            if let Some(ValueKind::Logic {
                op: LogicOp::And,
                left,
                right,
            }) = found
                && parts.len() < PARTS
            {
                parts.extend([*left, *right]);
            }
        }
        false
    }
}
