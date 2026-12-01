//! The instructions that run before a jump table's index load along one path, the way the loader
//! keeps its block history (`loader::analysis::cfg`): a switch's bound may sit on either edge of
//! its conditional branch, with the other edge's code between them in address order
//! (Estival `0x1404601e9`: `cmp rcx,0xf; jbe in_range; <out-of-range path>; in_range: ...`), or
//! before an earlier table's jump, when the load is in one of that table's arms and its selector
//! was copied before the first jump (Neptunia x SK `0x140787eb2`, reached through the table at
//! `0x140787a2b`).

use std::collections::BTreeMap;

use iced_x86::{FlowControl, Instruction};

use crate::{DecodedFunction, JumpTable};

/// How many instructions before the load are searched: the loader's `JUMP_TABLE_HISTORY`.
pub const TABLE_HISTORY: usize = 16;

/// How many paths into one load are looked at.
const PATH_LIMIT: usize = 32;

/// For each address in a function, the instructions that transfer to it other than by falling
/// through: direct branches in address order, then the jumps of the tables recognised so far.
pub struct Predecessors(BTreeMap<u64, Vec<usize>>);

impl Predecessors {
    pub fn of(function: &DecodedFunction) -> Self {
        let mut by_target = BTreeMap::<u64, Vec<usize>>::new();
        for (index, instruction) in function.instructions.iter().enumerate() {
            if matches!(
                instruction.flow_control(),
                FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch
            ) {
                let target = instruction.near_branch_target();
                by_target.entry(target).or_default().push(index);
            }
        }
        Self(by_target)
    }

    /// Adds a recognised table's jump as a way into each of its targets.
    pub fn add_table(&mut self, function: &DecodedFunction, table: &JumpTable) {
        let instructions = &function.instructions;
        let Ok(jump) = instructions.binary_search_by_key(&table.branch, Instruction::ip) else {
            return;
        };
        for target in &table.targets {
            let sources = self.0.entry(*target).or_default();
            if !sources.contains(&jump) {
                sources.push(jump);
            }
        }
    }
}

/// The paths of up to [`TABLE_HISTORY`] instructions that lead to instruction `at`, each oldest
/// first. A path steps to the previous instruction while that falls through to the current one,
/// and to each branch or table jump that targets the current one; it ends where nothing leads
/// in or it would repeat. The first path prefers the fall-through, then the first branch, and
/// ends at its first repeat; the others follow, at most [`PATH_LIMIT`] in all.
pub fn paths_before(
    function: &DecodedFunction,
    at: usize,
    predecessors: &Predecessors,
) -> Vec<Vec<Instruction>> {
    let mut paths = Vec::new();
    walk(function, predecessors, at, &mut Vec::new(), &mut paths);
    paths
}

fn walk(
    function: &DecodedFunction,
    predecessors: &Predecessors,
    index: usize,
    path: &mut Vec<usize>,
    paths: &mut Vec<Vec<Instruction>>,
) {
    if paths.len() >= PATH_LIMIT {
        return;
    }
    let instructions = &function.instructions;
    let ip = instructions[index].ip();
    let mut steps: Vec<usize> = index
        .checked_sub(1)
        .filter(|before| falls_through(&instructions[*before], ip))
        .into_iter()
        .collect();
    steps.extend(predecessors.0.get(&ip).into_iter().flatten());
    let repeats = steps.first().is_some_and(|step| path.contains(step));
    steps.retain(|step| !path.contains(step));
    let full = path.len() >= TABLE_HISTORY;
    if full || repeats || steps.is_empty() {
        let ordered = path.iter().rev().map(|step| instructions[*step]);
        paths.push(ordered.collect());
    }
    if full {
        return;
    }
    for step in steps {
        path.push(step);
        walk(function, predecessors, step, path, paths);
        path.pop();
    }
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
