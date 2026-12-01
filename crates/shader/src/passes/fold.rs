use crate::model::{Program, ValueId, ValueKind};

/// Constant propagation: an operation whose operands are all known and whose result the CPU
/// can compute exactly becomes a constant word or a known lane bit. Values are in topological
/// order, so one forward walk reaches a fixed point.
pub(crate) fn fold(program: &mut Program) {
    for index in 0..program.values.len() {
        let kind_of = |id: ValueId| program.values.get(id.0 as usize).map(|value| &value.kind);
        let constant = |id: ValueId| match kind_of(id)? {
            ValueKind::Constant(constant) => Some(*constant),
            _ => None,
        };
        let flag = |id: ValueId| match kind_of(id)? {
            ValueKind::Flag(flag) => Some(*flag),
            _ => None,
        };
        let folded = match program.values[index].kind {
            ValueKind::Unary { op, value } => constant(value)
                .and_then(|value| op.evaluate(value))
                .map(ValueKind::Constant),
            ValueKind::Binary { op, left, right } => constant(left)
                .zip(constant(right))
                .and_then(|(left, right)| op.evaluate(left, right))
                .map(ValueKind::Constant),
            ValueKind::Ternary { op, operands } => operands
                .map(constant)
                .into_iter()
                .collect::<Option<Vec<u32>>>()
                .and_then(|words| op.evaluate([words[0], words[1], words[2]]))
                .map(ValueKind::Constant),
            ValueKind::Compare {
                domain,
                mask,
                left,
                right,
            } => constant(left)
                .zip(constant(right))
                .map(|(left, right)| ValueKind::Flag(domain.compare(mask, left, right))),
            ValueKind::Logic { op, left, right } => flag(left)
                .zip(flag(right))
                .map(|(left, right)| ValueKind::Flag(op.evaluate(left, right))),
            ValueKind::LogicNot { value } => flag(value).map(|value| ValueKind::Flag(!value)),
            // A select whose condition is known is its chosen arm, when that arm is known.
            ValueKind::Select {
                condition,
                if_true,
                if_false,
            } => flag(condition).and_then(|condition| {
                let arm = if condition { if_true } else { if_false };
                match kind_of(arm)? {
                    known @ (ValueKind::Constant(_) | ValueKind::Flag(_)) => Some(known.clone()),
                    _ => None,
                }
            }),
            _ => None,
        };
        if let Some(kind) = folded {
            program.values[index].kind = kind;
        }
    }
}
