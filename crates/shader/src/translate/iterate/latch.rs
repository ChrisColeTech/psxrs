//! A loop the group turns together (`carry.rs`, `group_again`) goes on turning for a thread
//! that is done, with its predicate off, so the predicate of an exit edge made in the last
//! turn is not the thread's own: a thread that left early would reach the code after the loop
//! with nothing on. Each exit edge (a forward branch out, and the fall-through past the last
//! backward branch) is therefore a loop variable that ORs in the turn's edge, and the code
//! after the loop reads the latched value in its place.

use std::collections::BTreeMap;

use crate::constants::{FIELD_BRANCH, LOOP_MANY_EXITS};
use crate::model::{Error, Instruction, LogicOp, SubgroupOp, ValueId, ValueKind};
use crate::translate::Translator;
use crate::translate::carry::Opened;

/// Where an exit edge of the loop is kept: the `index`th edge to a target, or the fall-through.
#[derive(Clone, Copy)]
pub(super) enum Exit {
    Edge(usize, usize),
    Fall,
}

/// What a finished pass of a loop body says is left to do.
pub(super) enum Ending {
    Done,
    /// Translate again with this many exit latches.
    Latch(usize),
}

impl Translator<'_> {
    /// The ways out the body just translated made, edges that are not known to be off.
    fn exits(&self, before: &BTreeMap<usize, Vec<ValueId>>) -> Vec<Exit> {
        let mut exits = Vec::new();
        for (target, edges) in &self.pending {
            let old = before.get(target).map_or(0, Vec::len);
            for (index, edge) in edges.iter().enumerate().skip(old) {
                if self.known(*edge) != Some(false) {
                    exits.push(Exit::Edge(*target, index));
                }
            }
        }
        if self.known(self.active) != Some(false) {
            exits.push(Exit::Fall);
        }
        exits
    }

    /// What to do with a loop whose body was translated without further loop variables.
    pub(super) fn ending(
        &mut self,
        header: &Instruction,
        arrived: ValueId,
        before: &BTreeMap<usize, Vec<ValueId>>,
        latched: usize,
    ) -> Result<Ending, Error> {
        if latched > 0 {
            return Ok(Ending::Done);
        }
        let one_way_out = self.join_single_exit(arrived, before);
        let grouped = self.program.loops.last().is_some_and(|last| {
            let kind = self.kind_of(last.again);
            matches!(kind, Some(ValueKind::Subgroup(SubgroupOp::AnyInGroup, _)))
        });
        if !grouped || one_way_out {
            return Ok(Ending::Done);
        }
        match self.exits(before).len() {
            0 => Err(self.error(header, FIELD_BRANCH, LOOP_MANY_EXITS)),
            exits => Ok(Ending::Latch(exits)),
        }
    }

    /// Replaces each exit edge of the turn by the latch's value at the end of it.
    pub(super) fn latch_exits(
        &mut self,
        header: &Instruction,
        opened: &mut Opened,
        before: &BTreeMap<usize, Vec<ValueId>>,
    ) -> Result<(), Error> {
        if opened.latches.is_empty() {
            return Ok(());
        }
        let exits = self.exits(before);
        if exits.len() != opened.latches.len() {
            return Err(self.error(header, FIELD_BRANCH, LOOP_MANY_EXITS));
        }
        let mut nexts = Vec::with_capacity(exits.len());
        for (exit, (variable, _)) in exits.iter().zip(&opened.latches) {
            let edge = match *exit {
                Exit::Edge(target, index) => self
                    .pending
                    .get(&target)
                    .and_then(|edges| edges.get(index))
                    .copied(),
                Exit::Fall => Some(self.active),
            };
            let Some(edge) = edge else {
                return Err(self.error(header, FIELD_BRANCH, LOOP_MANY_EXITS));
            };
            let kind = ValueKind::Logic {
                op: LogicOp::Or,
                left: *variable,
                right: edge,
            };
            let next = self.bit(kind)?;
            match *exit {
                Exit::Edge(target, index) => {
                    if let Some(slot) = self
                        .pending
                        .get_mut(&target)
                        .and_then(|edges| edges.get_mut(index))
                    {
                        *slot = next;
                    }
                }
                Exit::Fall => self.active = next,
            }
            nexts.push(next);
        }
        opened.latch_nexts = nexts;
        Ok(())
    }
}
