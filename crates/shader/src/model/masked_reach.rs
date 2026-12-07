//! What a loaded texel reaches (`masked_loads.rs`): the values and effects that depend on it
//! under what is assumed of the lane bits.

use std::collections::HashMap;

use super::masked_atoms::{Bit, evaluate, kind};
use super::{LogicOp, Operation, Program, ValueId, ValueKind, ValueType};

pub(super) type Assumed = Vec<(ValueId, bool)>;

/// Whether the lane bit `id` can't be true given `base`: with every compare that has to be true
/// for it to be (the leaves of its ANDs) taken as true, it is false. A bit that is that
/// everywhere is no dependence, and a select on it takes its other arm.
fn never_true(
    program: &Program,
    base: &Assumed,
    id: ValueId,
    refined: &mut HashMap<u32, bool>,
) -> bool {
    if let Some(known) = refined.get(&id.0) {
        return *known;
    }
    let conditions = |at: ValueId| {
        let selected = program.values.iter().map(|it| &it.kind);
        let mut selected = selected.filter_map(|it| match it {
            ValueKind::Select { condition, .. } => Some(*condition),
            _ => None,
        });
        selected.any(|it| it == at)
    };
    let mut assumed = base.clone();
    let mut open = vec![id];
    while let Some(at) = open.pop() {
        match kind(program, at) {
            Some(ValueKind::Logic {
                op: LogicOp::And,
                left,
                right,
            }) => {
                open.extend([*left, *right]);
                // A bit some select tests: the lanes it holds in are what the rest is judged in.
                if at != id && conditions(at) {
                    assumed.push((at, true));
                }
            }
            Some(ValueKind::Compare { .. }) => assumed.push((at, true)),
            _ if conditions(at) => assumed.push((at, true)),
            _ => {}
        }
    }
    let found = evaluate(program, &assumed)[id.0 as usize] == Bit::No;
    refined.insert(id.0, found);
    found
}

/// Whether anything an effect uses depends on the loaded `texel`, under `bits` (`base` are
/// the assumptions they were worked out under).
pub(super) fn reaches(program: &Program, texel: ValueId, base: &Assumed, bits: &[Bit]) -> bool {
    let mut refined = HashMap::new();
    let mut depends = vec![false; program.values.len()];
    for (index, value) in program.values.iter().enumerate() {
        // A value not yet worked out (an operand after its user) counts as dependent.
        let on = |at: ValueId| at.0 as usize >= index || depends[at.0 as usize];
        let found = if ValueId(index as u32) == texel {
            true
        } else if bits[index] != Bit::Unknown {
            false
        } else if let ValueKind::Select {
            condition,
            if_true,
            if_false,
        } = &value.kind
        {
            match bits.get(condition.0 as usize) {
                Some(Bit::Yes) => on(*if_true),
                Some(Bit::No) => on(*if_false),
                _ if !(on(*condition) || on(*if_true) || on(*if_false)) => false,
                _ if never_true(program, base, *condition, &mut refined) => on(*if_false),
                _ => on(*condition) || on(*if_true) || on(*if_false),
            }
        } else {
            let any = value.kind.operands().into_iter().any(on);
            any && !(value.ty == ValueType::Bool
                && never_true(program, base, ValueId(index as u32), &mut refined))
        };
        depends[index] = found;
    }
    let operands = program.block.iter().flat_map(Operation::operands);
    operands
        .into_iter()
        .any(|at| depends.get(at.0 as usize).copied().unwrap_or(true))
}
