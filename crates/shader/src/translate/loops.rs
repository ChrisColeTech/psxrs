//! Natural loops. A backward branch closes a loop whose header is its target; the loop is
//! translated when the header dominates the branch (the loop is reducible), when it lies in
//! one stretch of the program from its header to its last backward branch, and when nothing
//! enters that stretch except through the header. Compiled code lays its loops out this way.

use std::collections::BTreeMap;

use super::control_graph::{Graph, index_at};
use super::waterfall::{self, Waterfall};
use crate::constants::{LOOP_IRREDUCIBLE, LOOP_OVERLAPS, LOOP_SIDE_ENTRY};
use crate::formats::branch_target;
use crate::model::{FlowRefusal, Instruction};

/// The loops of a program: the index of each header instruction to the index of the last
/// backward branch to it. Loops nest or are disjoint.
#[derive(Default)]
pub(crate) struct LoopPlan {
    pub latches: BTreeMap<usize, usize>,
    /// The loops among them that are waterfall loops (`waterfall.rs`), by header.
    pub waterfalls: BTreeMap<usize, Waterfall>,
    /// The program's blocks, and each instruction's byte offset.
    graph: Graph,
    offsets: Vec<usize>,
}

impl LoopPlan {
    /// Whether every path from the program's start to the instruction at byte `read` runs the
    /// one at byte `write` first: `write` comes first in their block, or its block dominates
    /// the read's. For a `write` outside every loop.
    pub fn runs_first(&self, write: usize, read: usize) -> bool {
        let index = |offset: usize| self.offsets.binary_search(&offset).ok();
        let (Some(write), Some(read)) = (index(write), index(read)) else {
            return false;
        };
        let blocks = (self.graph.block_of(write), self.graph.block_of(read));
        match blocks.0 == blocks.1 {
            true => write < read,
            false => self.graph.dominates(blocks.0, blocks.1),
        }
    }
}

pub(crate) fn plan(instructions: &[Instruction]) -> Result<LoopPlan, FlowRefusal> {
    let graph = Graph::build(instructions);
    let refuse = |index: usize, reason| FlowRefusal {
        offset: instructions[index].offset,
        reason,
    };
    let edges: Vec<(usize, usize)> = instructions
        .iter()
        .enumerate()
        .filter_map(|(index, instruction)| {
            let target = index_at(instructions, branch_target(instruction)?)?;
            Some((index, target))
        })
        .collect();
    let mut latches = BTreeMap::new();
    for &(index, target) in edges.iter().filter(|(index, target)| target <= index) {
        if !graph.dominates(graph.block_of(target), graph.block_of(index)) {
            return Err(refuse(index, LOOP_IRREDUCIBLE));
        }
        let latch = latches.entry(target).or_insert(index);
        *latch = index.max(*latch);
    }
    for (&head, &latch) in &latches {
        if let Some((_, &inner)) = latches
            .range(head + 1..=latch)
            .find(|(_, inner)| **inner > latch)
        {
            return Err(refuse(inner, LOOP_OVERLAPS));
        }
        let enters =
            |(index, target): &&(usize, usize)| *index < head && head < *target && *target <= latch;
        if let Some(&(index, _)) = edges.iter().find(enters) {
            return Err(refuse(index, LOOP_SIDE_ENTRY));
        }
    }
    // A waterfall loop has one way back.
    let one_way_back =
        |head: usize| edges.iter().filter(|(_, target)| *target == head).count() == 1;
    let waterfalls = latches
        .iter()
        .filter(|(head, _)| one_way_back(**head))
        .filter_map(|(&head, &latch)| Some((head, waterfall::shape(instructions, head, latch)?)))
        .collect();
    Ok(LoopPlan {
        latches,
        waterfalls,
        graph,
        offsets: instructions.iter().map(|it| it.offset).collect(),
    })
}
