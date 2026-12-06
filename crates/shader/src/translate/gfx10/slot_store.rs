//! Stores at a slot a counter gave: `buffer_atomic_add ... glc` takes numbers from a counter,
//! and the lane stores its record at the number it got (`v_add_nc_u32 v, s, v` first, as GTA
//! VI's GPU-driven compute writes it). The index isn't over the thread numbers, so no rule of
//! the dispatch's check places it; the store instead runs only where the console's range check
//! keeps it (`kept_dword`, as an atomic's), and the check shows that no two threads get one
//! slot (`model/dispatch_slots.rs`). Recorded as a `SlotStore`.

use super::super::built::Descriptor;
use crate::model::{BinaryOp, DwordUpdate, Error, Operation, SlotStore, ValueId, ValueKind};
use crate::translate::Translator;

impl Translator<'_> {
    /// The buffer update's result `id` is where `lane` is on: the result, or a write of it
    /// under a predicate the lane implies.
    fn update_result(&self, id: ValueId, lane: ValueId) -> Option<ValueId> {
        match self.program.values.get(id.0 as usize)?.kind {
            ValueKind::UpdateResult => {
                let found = |effect: &Operation| {
                    let update = match effect {
                        Operation::StoreDword { update, .. } => update,
                        _ => return false,
                    };
                    matches!(update, Some(DwordUpdate { result: Some(result), .. }) if *result == id)
                };
                self.program.block.iter().any(found).then_some(id)
            }
            ValueKind::Select {
                condition, if_true, ..
            } if self.implies(lane, condition) => self.update_result(if_true, lane),
            _ => None,
        }
    }

    /// An index that is a buffer update's result, or one plus another word.
    fn counter_slot(&self, index: ValueId, lane: ValueId) -> Option<(ValueId, Option<ValueId>)> {
        if let Some(result) = self.update_result(index, lane) {
            return Some((result, None));
        }
        let ValueKind::Binary {
            op: BinaryOp::Add,
            left,
            right,
        } = self.program.values.get(index.0 as usize)?.kind
        else {
            return None;
        };
        let at = |result: ValueId, plus: ValueId| (result, Some(plus));
        (self
            .update_result(left, lane)
            .map(|result| at(result, right)))
        .or_else(|| {
            self.update_result(right, lane)
                .map(|result| at(result, left))
        })
    }

    /// The guard of a dword store at `byte` in its record `(index, inside)`: `lane`, and where
    /// the index is a slot, the console's range rule too (the module's doc).
    pub(in crate::translate) fn slot_guard(
        &mut self,
        descriptor: &Descriptor,
        (record, byte): (Option<(ValueId, ValueId)>, ValueId),
        lane: ValueId,
    ) -> Result<ValueId, Error> {
        let Some((index, inside)) = record else {
            return Ok(lane);
        };
        let Some((result, plus)) = self.counter_slot(index, lane) else {
            return Ok(lane);
        };
        let kept = self.kept_dword(descriptor, (Some(index), inside, byte))?;
        self.program.slots.push(SlotStore {
            place: byte,
            result,
            plus,
        });
        self.and(lane, kept)
    }
}
