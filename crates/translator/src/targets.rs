use std::collections::{BTreeSet, HashSet};

use iced_x86::{FlowControl, Instruction, Mnemonic};

use crate::DecodedFunction;
use crate::lower::{Lowered, lower};

/// The function's end, when its last instruction can continue there: anything but a return, an
/// unconditional jump or a stop. A call counts, because it may return.
pub(crate) fn continues_at(function: &DecodedFunction) -> Option<u64> {
    let continues = match lower(function.instructions.last()?).ok()? {
        Lowered::Code(_)
        | Lowered::Call(_)
        | Lowered::IndirectCall(_)
        | Lowered::ExpressionBranch { .. } => true,
        Lowered::Branch { condition, .. } => condition.is_some(),
        Lowered::Stop(_)
        | Lowered::Return(_)
        | Lowered::IndirectJump(_)
        | Lowered::Unsupported(..) => false,
    };
    continues.then_some(function.end)
}

/// The function's end, when it is reached only if a call returns: nothing but `nop`s that no
/// direct jump or switch case reaches lies between. Compilers end a function this way after a
/// call that never returns, such as `__stack_chk_fail`, but nothing here proves that it does not.
pub fn end_after_call(function: &DecodedFunction) -> Option<u64> {
    let end = continues_at(function)?;
    let mut reached: HashSet<u64> = function
        .jump_tables()
        .into_iter()
        .flat_map(|table| table.targets)
        .collect();
    reached.extend(function.instructions.iter().filter_map(direct_target));
    let mut next = end;
    for instruction in function.instructions.iter().rev() {
        if instruction.next_ip() != next {
            return None;
        }
        if instruction.is_call_near() || instruction.is_call_near_indirect() {
            return Some(end);
        }
        if instruction.mnemonic() != Mnemonic::Nop || reached.contains(&instruction.ip()) {
            return None;
        }
        next = instruction.ip();
    }
    None
}

fn direct_target(instruction: &Instruction) -> Option<u64> {
    matches!(
        instruction.flow_control(),
        FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch
    )
    .then(|| instruction.near_branch_target())
}

/// Where the function's direct jumps, its switch cases and its end leave its instructions, one
/// entry per jump and per distinct case. The emitter sends each to the dispatcher, which only
/// reaches the start of a function. An end after a call is left to `end_after_call`.
pub fn leaving_targets(function: &DecodedFunction) -> Vec<u64> {
    let own: HashSet<u64> = function.instructions.iter().map(Instruction::ip).collect();
    let direct = function.instructions.iter().filter_map(direct_target);
    let end = continues_at(function).filter(|_| end_after_call(function).is_none());
    let cases = function
        .jump_tables()
        .into_iter()
        .flat_map(|table| table.targets.into_iter().collect::<BTreeSet<u64>>());
    direct
        .chain(cases)
        .chain(end)
        .filter(|target| !own.contains(target))
        .collect()
}
