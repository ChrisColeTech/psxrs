//! The instructions that run before a jump table's index load along one path, the way the loader
//! keeps its block history (`loader::analysis::cfg`): a switch's bound may sit on either edge of
//! its conditional branch, with the other edge's code between them in address order
//! (Estival `0x1404601e9`: `cmp rcx,0xf; jbe in_range; <out-of-range path>; in_range: ...`).

use std::collections::BTreeSet;

use iced_x86::{FlowControl, Instruction};

use crate::DecodedFunction;

/// How many instructions before the load are searched: the loader's `JUMP_TABLE_HISTORY`.
pub const TABLE_HISTORY: usize = 16;

/// Up to [`TABLE_HISTORY`] instructions before instruction `at`, oldest first. The walk steps to
/// the previous instruction while it falls through to the current one; otherwise it continues
/// from the first branch in the function that targets the current instruction, and stops where
/// there is none or the path repeats.
pub fn path_before(function: &DecodedFunction, at: usize) -> Vec<Instruction> {
    let instructions = &function.instructions;
    let mut path = Vec::new();
    let mut seen = BTreeSet::new();
    let mut index = at;
    while path.len() < TABLE_HISTORY {
        let ip = instructions[index].ip();
        let previous = index
            .checked_sub(1)
            .filter(|before| falls_through(&instructions[*before], ip));
        let Some(next) = previous.or_else(|| {
            instructions
                .iter()
                .position(|instruction| branches_to(instruction, ip))
        }) else {
            break;
        };
        if !seen.insert(next) {
            break;
        }
        path.push(instructions[next]);
        index = next;
    }
    path.reverse();
    path
}

fn falls_through(instruction: &Instruction, ip: u64) -> bool {
    instruction.next_ip() == ip
        && !matches!(
            instruction.flow_control(),
            FlowControl::UnconditionalBranch
                | FlowControl::IndirectBranch
                | FlowControl::Return
                | FlowControl::Interrupt
                | FlowControl::Exception
        )
}

fn branches_to(instruction: &Instruction, ip: u64) -> bool {
    matches!(
        instruction.flow_control(),
        FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch
    ) && instruction.near_branch_target() == ip
}
