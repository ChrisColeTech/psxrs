//! The control-flow graph of a decoded program: basic blocks and the edges its branches make.

use std::collections::BTreeSet;

use crate::constants::opcodes::sopp;
use crate::formats::branch_target;
use crate::model::{Class, Instruction};

pub(crate) struct Block {
    /// The index of the block's first instruction; it ends where the next block starts.
    pub first: usize,
    /// The blocks control can go to next: the branch target first, then the fall-through.
    pub successors: Vec<usize>,
}

#[derive(Default)]
pub(crate) struct Graph {
    pub blocks: Vec<Block>,
}

/// The index of the instruction at a byte offset.
pub(super) fn index_at(instructions: &[Instruction], offset: usize) -> Option<usize> {
    instructions
        .binary_search_by_key(&offset, |instruction| instruction.offset)
        .ok()
}

fn is(instruction: &Instruction, opcode: u16) -> bool {
    instruction.class == Class::Sopp && instruction.opcode == opcode
}

impl Graph {
    pub fn build(instructions: &[Instruction]) -> Self {
        let target = |instruction: &Instruction| {
            branch_target(instruction).and_then(|offset| index_at(instructions, offset))
        };
        let mut leaders = BTreeSet::new();
        for (index, instruction) in instructions.iter().enumerate() {
            if index == 0 {
                leaders.insert(0);
            }
            leaders.extend(target(instruction));
            let ends = branch_target(instruction).is_some() || is(instruction, sopp::S_ENDPGM);
            if ends && index + 1 < instructions.len() {
                leaders.insert(index + 1);
            }
        }
        let starts: Vec<usize> = leaders.into_iter().collect();
        let block_of = |index: usize| starts.partition_point(|start| *start <= index).max(1) - 1;
        let mut blocks = Vec::with_capacity(starts.len());
        for (number, first) in starts.iter().enumerate() {
            let last = starts
                .get(number + 1)
                .map_or(instructions.len(), |next| *next)
                - 1;
            let instruction = &instructions[last];
            let mut successors: Vec<usize> =
                target(instruction).map(block_of).into_iter().collect();
            let falls = !is(instruction, sopp::S_ENDPGM) && !is(instruction, sopp::S_BRANCH);
            if falls && last + 1 < instructions.len() && !successors.contains(&(number + 1)) {
                successors.push(number + 1);
            }
            let first = *first;
            blocks.push(Block { first, successors });
        }
        Self { blocks }
    }

    /// The block an instruction is in.
    pub fn block_of(&self, index: usize) -> usize {
        self.blocks
            .partition_point(|block| block.first <= index)
            .max(1)
            - 1
    }

    /// Whether every path from the entry to `block` goes through `through`: the entry cannot
    /// reach `block` once `through` is taken out of the graph.
    pub fn dominates(&self, through: usize, block: usize) -> bool {
        if through == block || through == 0 {
            return true;
        }
        let mut seen = vec![false; self.blocks.len()];
        let mut stack = vec![0];
        while let Some(current) = stack.pop() {
            if current == through || seen.get(current).copied().unwrap_or(true) {
                continue;
            }
            if current == block {
                return false;
            }
            seen[current] = true;
            stack.extend(&self.blocks[current].successors);
        }
        true
    }
}
