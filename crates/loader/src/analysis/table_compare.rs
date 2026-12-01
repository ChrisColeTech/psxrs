//! What one compare on a path proves about the compared value. The branches that read its flags
//! decide, with the edge the path took: `cmp ecx,4; jne next; next: jae out` bounds ecx below 4
//! by its second branch (GTA VI `0x148e6f68e`), and `cmp al,0xe0; jae in` with the branch taken
//! bounds nothing from above (GTA VI `0x140cf7bcc`).

use iced_x86::{FlowControl, Instruction, InstructionInfoFactory, Mnemonic, OpAccess, Register};

use crate::constants::MAX_JUMP_TABLE_ENTRIES;

/// Entries proven by `cmp reg, value` at `path[position]`; None when no branch on its flags
/// bounds the value from above, or beyond the table limit. The last branch of a path that ends
/// there is read as the one that guards the table.
pub(super) fn entries(path: &[Instruction], position: usize, value: u64) -> Option<usize> {
    let mut below = false;
    let mut at_most = false;
    let mut differs = false;
    for index in position + 1..path.len() {
        let step = &path[index];
        if step.flow_control() != FlowControl::ConditionalBranch {
            if step.rflags_modified() != 0 {
                break;
            }
            continue;
        }
        let taken = path.get(index + 1).map(|next| next.ip() != step.next_ip());
        match (step.mnemonic(), taken) {
            (Mnemonic::Jae | Mnemonic::Jge, Some(false) | None)
            | (Mnemonic::Jb | Mnemonic::Jl, Some(true) | None) => below = true,
            (Mnemonic::Ja | Mnemonic::Jg, Some(false) | None)
            | (Mnemonic::Jbe | Mnemonic::Jle, Some(true) | None) => at_most = true,
            (Mnemonic::Je, Some(false)) | (Mnemonic::Jne, Some(true)) => differs = true,
            _ => {}
        }
    }
    let value = usize::try_from(value).ok()?;
    let count = match (below, at_most) {
        (true, _) => value,
        (_, true) if differs => value,
        (_, true) => value.checked_add(1)?,
        _ => return None,
    };
    (count > 0 && count <= MAX_JUMP_TABLE_ENTRIES).then_some(count)
}

/// Whether the branch after the compare at `path[position]` leaves the compared value different
/// from the immediate on this path.
pub(super) fn excludes_equal(path: &[Instruction], position: usize) -> bool {
    matches!(
        (path.get(position + 1), path.get(position + 2)),
        (Some(branch), Some(next)) if (branch.mnemonic() == Mnemonic::Je
            && next.ip() == branch.next_ip())
            || (branch.mnemonic() == Mnemonic::Jne && next.ip() != branch.next_ip())
    )
}

/// Whether `instruction` writes any part of the full register `register`, implicit operands
/// included.
pub(super) fn writes(instruction: &Instruction, register: Register) -> bool {
    InstructionInfoFactory::new()
        .info(instruction)
        .used_registers()
        .iter()
        .any(|used| {
            used.register().full_register() == register
                && matches!(
                    used.access(),
                    OpAccess::Write
                        | OpAccess::CondWrite
                        | OpAccess::ReadWrite
                        | OpAccess::ReadCondWrite
                )
        })
}
