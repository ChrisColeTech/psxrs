use std::collections::{BTreeSet, HashSet};

use iced_x86::{FlowControl, Instruction};

use crate::DecodedFunction;
use crate::lower::{Lowered, lower};

/// The function's end, when its last instruction can continue there: anything but a return, an
/// unconditional jump or a stop. A call counts, because it may return.
pub(crate) fn continues_at(function: &DecodedFunction) -> Option<u64> {
    let continues = match lower(function.instructions.last()?) {
        Ok(Lowered::Branch { condition, .. }) => condition.is_some(),
        Ok(Lowered::Return(_) | Lowered::IndirectJump(_) | Lowered::Unsupported(..)) | Err(_) => {
            false
        }
        Ok(_) => true,
    };
    continues.then_some(function.end)
}

/// Where the function's direct jumps, its switch cases and its end leave its instructions, one
/// entry per jump and per distinct case. The emitter sends each to the dispatcher, which only
/// reaches the start of a function.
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
        .chain(continues_at(function))
        .filter(|target| !own.contains(target))
        .collect()
}
