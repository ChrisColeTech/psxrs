//! Resumable classification from LSDA ownership and setjmp-family call targets.

use std::collections::BTreeSet;

use iced_x86::FlowControl;

use crate::DecodedFunction;

pub fn classify_resumable(
    functions: &[DecodedFunction],
    lsda_functions: &BTreeSet<u64>,
    setjmp_targets: &BTreeSet<u64>,
) -> BTreeSet<u64> {
    functions
        .iter()
        .filter(|function| {
            lsda_functions.contains(&function.start)
                || function.instructions.iter().any(|instruction| {
                    instruction.flow_control() == FlowControl::Call
                        && setjmp_targets.contains(&instruction.near_branch_target())
                })
        })
        .map(|function| function.start)
        .collect()
}
