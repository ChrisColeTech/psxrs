use std::collections::{BTreeSet, HashSet};

use iced_x86::{FlowControl, Instruction};

use crate::DecodedFunction;

/// Where the function's direct jumps and switch cases leave its instructions, one entry per
/// jump and per distinct case. The emitter sends each to the dispatcher, which only reaches the
/// start of a function.
pub fn leaving_targets(function: &DecodedFunction) -> Vec<u64> {
    let own: HashSet<u64> = function.instructions.iter().map(Instruction::ip).collect();
    let direct = function
        .instructions
        .iter()
        .filter(|instruction| {
            matches!(
                instruction.flow_control(),
                FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch
            )
        })
        .map(Instruction::near_branch_target);
    let cases = function
        .jump_tables()
        .into_iter()
        .flat_map(|table| table.targets.into_iter().collect::<BTreeSet<u64>>());
    direct
        .chain(cases)
        .filter(|target| !own.contains(target))
        .collect()
}
