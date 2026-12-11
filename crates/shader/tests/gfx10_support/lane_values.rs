//! A module's value for one thread, from its IR: the thread's number in `ThreadId(0)`, other
//! inputs and user data 0, and dword `d` of memory holding `d * 7 + 1`. For checking that a
//! value is the one a given lane computes (`v_readfirstlane_b32`'s lane 0).

use shader::{Input, Program, ValueId, ValueKind};

pub fn evaluated(program: &Program, thread: u32, id: ValueId) -> u32 {
    evaluated_at(program, [thread, 0, 0], id)
}

/// As `evaluated`, for the thread whose numbers along x, y and z are `ids`.
pub fn evaluated_at(program: &Program, ids: [u32; 3], id: ValueId) -> u32 {
    let at = |id| evaluated_at(program, ids, id);
    match &program.values[id.0 as usize].kind {
        ValueKind::Constant(value) => *value,
        ValueKind::Flag(value) => u32::from(*value),
        ValueKind::Input(Input::ThreadId(axis @ 0..=2)) => ids[usize::from(*axis)],
        ValueKind::Input(_) | ValueKind::UserData(_) | ValueKind::Buffer { .. } => 0,
        ValueKind::BufferWord { dword, .. } => at(*dword) * 7 + 1,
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
        } => at(if at(*condition) != 0 {
            *if_true
        } else {
            *if_false
        }),
        other => panic!("{other:?}"),
    }
}
