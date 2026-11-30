use crate::model::Program;

/// Marks the values the program's effects reach. Operands precede their users in the arena, so
/// one backward walk is enough.
pub(crate) fn live(program: &Program) -> Vec<bool> {
    let mut live = vec![false; program.values.len()];
    for operation in &program.block {
        for operand in operation.operands() {
            if let Some(flag) = live.get_mut(operand.0 as usize) {
                *flag = true;
            }
        }
    }
    for index in (0..program.values.len()).rev() {
        if !live[index] {
            continue;
        }
        for operand in program.values[index].kind.operands() {
            if let Some(flag) = live.get_mut(operand.0 as usize) {
                *flag = true;
            }
        }
    }
    live
}
