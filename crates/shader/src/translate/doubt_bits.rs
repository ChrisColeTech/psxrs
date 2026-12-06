//! When a predicate implies a doubt (`doubts.rs`). This makes no IR value. Masks written in a
//! block are selects that keep the old bit for the lanes elsewhere: where the block's own
//! predicate holds, such a select is its written arm.

use super::Translator;
use super::doubts::join;
use super::registers::Slot;
use crate::model::{Error, LogicOp, Operand, ValueId, ValueKind};

impl Translator<'_> {
    pub(super) fn kind_of(&self, id: ValueId) -> Option<&ValueKind> {
        self.program
            .values
            .get(id.0 as usize)
            .map(|value| &value.kind)
    }

    /// The bits that hold wherever all of `bits` do: their ANDs' sides, and the written arm of
    /// a select whose condition is among them.
    fn holding(&self, bits: &[ValueId]) -> Vec<ValueId> {
        let mut held: Vec<ValueId> = Vec::new();
        let mut open = bits.to_vec();
        loop {
            while let Some(id) = open.pop() {
                if held.contains(&id) {
                    continue;
                }
                held.push(id);
                if let Some(ValueKind::Logic {
                    op: LogicOp::And,
                    left,
                    right,
                }) = self.kind_of(id)
                {
                    open.extend([*left, *right]);
                }
            }
            for id in &held {
                if let Some(ValueKind::Select {
                    condition, if_true, ..
                }) = self.kind_of(*id)
                    && held.contains(condition)
                    && !held.contains(if_true)
                {
                    open.push(*if_true);
                }
            }
            if open.is_empty() {
                return held;
            }
        }
    }

    /// Whether `bit` holds wherever all of `held` do.
    fn follows(&self, held: &[ValueId], bit: ValueId) -> bool {
        if held.contains(&bit) || self.known(bit) == Some(true) {
            return true;
        }
        match self.kind_of(bit) {
            Some(ValueKind::Logic {
                op: LogicOp::And,
                left,
                right,
            }) => self.follows(held, *left) && self.follows(held, *right),
            Some(ValueKind::Select {
                condition, if_true, ..
            }) => self.follows(held, *condition) && self.follows(held, *if_true),
            _ => false,
        }
    }

    /// Whether `bit` holds wherever `predicate` does.
    pub(super) fn covers(&self, predicate: ValueId, bit: ValueId) -> bool {
        self.follows(&self.holding(&[predicate]), bit) || self.entails(&[predicate], bit)
    }

    /// Whether the reader's or writer's predicate implies `bit`: the block's, and for a
    /// vector register EXEC too.
    pub(super) fn implied(&self, operand: Operand, bit: ValueId) -> bool {
        let mut predicate = vec![self.active];
        if let (Operand::Vgpr(_), Slot::Value(exec)) = (operand, &self.registers.exec) {
            predicate.push(*exec);
        }
        self.follows(&self.holding(&predicate), bit) || self.entails(&predicate, bit)
    }

    /// `s_wqm_b64`'s result is right only where its source's bit is on. A mask written in a
    /// block is a select that keeps the old bit for the lanes elsewhere. On the hardware the
    /// write was the whole wave's, so the bit is the one that the lanes here wrote.
    pub(super) fn whole_quads(&mut self, mut source: ValueId) -> Result<(), Error> {
        while let ValueKind::Select {
            condition, if_true, ..
        } = self.program.value(source)?.kind
        {
            if !self.covers(self.active, condition) {
                break;
            }
            source = if_true;
        }
        if self.known(source) != Some(true) {
            join(&mut self.doubts.read, &[source]);
        }
        Ok(())
    }

    /// The doubts of `left AND right`.
    pub(super) fn and_doubts(
        &self,
        (left, mut from_left): (ValueId, Vec<ValueId>),
        (right, mut from_right): (ValueId, Vec<ValueId>),
    ) -> Vec<ValueId> {
        if from_left.is_empty() {
            from_right.retain(|bit| !self.covers(left, *bit));
        } else if from_right.is_empty() {
            from_left.retain(|bit| !self.covers(right, *bit));
        }
        join(&mut from_left, &from_right);
        from_left
    }
}
