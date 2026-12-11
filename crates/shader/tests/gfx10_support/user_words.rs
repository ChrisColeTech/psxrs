//! A value of a dispatch's IR at the first thread of the first group, worked out from user
//! data and constants (`gfx10_table_store_formats`).

use shader::{Program, ValueId, ValueKind};

/// A stored value, from user data and constants.
pub fn word(program: &Program, user: &[u32], id: ValueId) -> u32 {
    let at = |id| word(program, user, id);
    match &program.values[id.0 as usize].kind {
        ValueKind::Constant(value) => *value,
        ValueKind::Flag(value) => u32::from(*value),
        ValueKind::UserData(index) => user[usize::from(*index)],
        // The first thread of the first group: record 0, byte 0 (the V#'s stride, a table word,
        // only multiplies the record's number).
        ValueKind::Input(_) | ValueKind::TableWord(_) => 0,
        ValueKind::Unary { op, value } => op.evaluate(at(*value)).expect("exact"),
        ValueKind::Binary { op, left, right } => op.evaluate(at(*left), at(*right)).expect("exact"),
        ValueKind::Compare {
            domain,
            mask,
            left,
            right,
        } => u32::from(domain.compare(*mask, at(*left), at(*right))),
        ValueKind::Logic { op, left, right } => {
            u32::from(op.evaluate(at(*left) != 0, at(*right) != 0))
        }
        ValueKind::LogicNot { value } => u32::from(at(*value) == 0),
        ValueKind::Select {
            condition,
            if_true,
            if_false,
        } => at([*if_false, *if_true][usize::from(at(*condition) != 0)]),
        other => panic!("{other:?}"),
    }
}
