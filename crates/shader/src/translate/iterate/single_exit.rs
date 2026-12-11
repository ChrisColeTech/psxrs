//! A loop that ends by one branch out and has no fall-through (an unconditional back branch)
//! lets every lane that entered it leave through that branch, and only that one: the loop ends
//! for a lane when it leaves. The predicate at the branch's target is then the one the lane
//! arrived at the loop with, not the union of the predicates of the last turn's edge, which
//! says the same but in cases no rule joins (`predicates.rs`).

use std::collections::BTreeMap;

use crate::constants::{FIELD_BRANCH, LOOP_MANY_EXITS};
use crate::model::{Error, Generation, Instruction, ShaderStage, SubgroupOp, ValueId, ValueKind};
use crate::translate::Translator;

impl Translator<'_> {
    /// Replaces what the loop added to the edges at its one exit target by `arrived`.
    pub(super) fn join_single_exit(
        &mut self,
        arrived: ValueId,
        before: &BTreeMap<usize, Vec<ValueId>>,
    ) -> bool {
        // Where it was measured: 81 GTA VI vertex programs lost their scalar loop variables
        // (`kept_words`) to the new form of the predicate, which holds the same.
        let measured = self.binary.generation == Generation::Gfx10
            && self.binary.stage == ShaderStage::Compute;
        if !measured || self.known(self.active) != Some(false) {
            return false;
        }
        let grown = |target: &usize, edges: &Vec<ValueId>| {
            before
                .get(target)
                .is_none_or(|old| old.len() != edges.len())
        };
        let targets: Vec<usize> = (self.pending.iter())
            .filter(|(target, edges)| grown(target, edges))
            .map(|(target, _)| *target)
            .collect();
        let [target] = targets[..] else {
            return false;
        };
        let mut edges = before.get(&target).cloned().unwrap_or_default();
        edges.push(arrived);
        self.pending.insert(target, edges);
        true
    }

    /// A loop the group turns together (`group_again`) must have one way out: a thread that
    /// is done goes on turning, so the predicate its exits make at the last turn is not its
    /// own; only the one exit's `arrived` is.
    pub(super) fn check_group_exits(
        &self,
        header: &Instruction,
        one_way_out: bool,
    ) -> Result<(), Error> {
        let grouped = self.program.loops.last().is_some_and(|last| {
            let kind = self.kind_of(last.again);
            matches!(kind, Some(ValueKind::Subgroup(SubgroupOp::AnyInGroup, _)))
        });
        if grouped && !one_way_out {
            return Err(self.error(header, FIELD_BRANCH, LOOP_MANY_EXITS));
        }
        Ok(())
    }
}
