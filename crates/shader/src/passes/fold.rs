use crate::model::{Program, ValueKind};

/// Constant propagation: an operation whose operands are all constants becomes a constant.
/// Values are in topological order, so one forward walk reaches a fixed point.
pub(crate) fn fold(program: &mut Program) {
    for index in 0..program.values.len() {
        let constant = |id: crate::model::ValueId| match program.values.get(id.0 as usize) {
            Some(value) => match value.kind {
                ValueKind::Constant(constant) => Some(constant),
                _ => None,
            },
            None => None,
        };
        let folded = match program.values[index].kind {
            ValueKind::Unary { op, value } => constant(value).map(|value| op.evaluate(value)),
            ValueKind::Binary { op, left, right } => constant(left)
                .zip(constant(right))
                .map(|(left, right)| op.evaluate(left, right)),
            _ => None,
        };
        if let Some(value) = folded {
            program.values[index].kind = ValueKind::Constant(value);
        }
    }
}
