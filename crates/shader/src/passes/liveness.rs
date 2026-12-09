use crate::model::{Program, ValueId};

fn mark(live: &mut [bool], id: ValueId) -> bool {
    match live.get_mut(id.0 as usize) {
        Some(flag) if !*flag => {
            *flag = true;
            true
        }
        _ => false,
    }
}

/// Marks the values the program's effects and loop conditions reach. Operands precede their
/// users in the arena, so one backward walk settles everything but the loop variables: a live
/// one makes its two sources live, and the later of them may sit after it, so the walk repeats
/// until nothing changes.
pub(crate) fn live(program: &Program) -> Vec<bool> {
    let mut live = vec![false; program.values.len()];
    for operation in &program.block {
        for operand in operation.operands() {
            mark(&mut live, operand);
        }
    }
    for repeated in &program.loops {
        mark(&mut live, repeated.again);
    }
    loop {
        for index in (0..program.values.len()).rev() {
            if !live[index] {
                continue;
            }
            for operand in program.values[index].kind.operands() {
                mark(&mut live, operand);
            }
        }
        let mut changed = false;
        // A live read that runs only where its lane does needs that lane's bit.
        for (read, lane) in &program.guarded {
            if live.get(read.0 as usize) == Some(&true) {
                changed |= mark(&mut live, *lane);
            }
        }
        for carry in program.loops.iter().flat_map(|repeated| &repeated.carried) {
            if live.get(carry.variable.0 as usize) == Some(&true) {
                changed |= mark(&mut live, carry.initial);
                changed |= mark(&mut live, carry.next);
            }
        }
        if !changed {
            return live;
        }
    }
}
