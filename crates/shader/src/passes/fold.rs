use crate::model::{Program, ValueId, ValueKind};

/// Constant propagation: an operation whose operands are all constants and whose result the
/// CPU can compute exactly becomes a constant. Values are in topological order, so one forward
/// walk reaches a fixed point.
pub(crate) fn fold(program: &mut Program) {
    for index in 0..program.values.len() {
        let constant = |id: ValueId| match program.values.get(id.0 as usize)?.kind {
            ValueKind::Constant(constant) => Some(constant),
            _ => None,
        };
        let folded = match program.values[index].kind {
            ValueKind::Unary { op, value } => constant(value).and_then(|value| op.evaluate(value)),
            ValueKind::Binary { op, left, right } => constant(left)
                .zip(constant(right))
                .and_then(|(left, right)| op.evaluate(left, right)),
            _ => None,
        };
        if let Some(value) = folded {
            program.values[index].kind = ValueKind::Constant(value);
        }
    }
}
