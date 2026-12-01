//! The entry count of a jump table, proven by a compare on a path into its index load.

use iced_x86::{Instruction, Mnemonic, OpKind, Register};

use crate::DecodedFunction;
use crate::operand::immediate;
use crate::table_path::{Predecessors, paths_before};

/// The entry count proven by a `cmp reg, imm` on a path into instruction `at` (the one that
/// indexes the table with `index`; [`crate::table_path`]): the first path that proves one.
pub fn bounded_count(
    function: &DecodedFunction,
    at: usize,
    index: Register,
    predecessors: &Predecessors,
) -> Option<usize> {
    paths_before(function, at, predecessors)
        .iter()
        .find_map(|path| bounded_on(path, index))
}

/// The count one path proves. The compared register is the selector itself, compared after its
/// last write, or the source of a `mov selector, source` copy that neither side overwrote in
/// between (`mov ecx,esi; cmp esi,16; ja ...; movsxd rcx,[rax+rcx*4]`).
fn bounded_on(window: &[Instruction], index: Register) -> Option<usize> {
    let selector = index.full_register();
    let copy = window
        .iter()
        .rposition(|instruction| writes(instruction, selector));
    let source = copy.and_then(|position| copied_from(&window[position]));
    for (position, instruction) in window.iter().enumerate().rev() {
        if instruction.mnemonic() != Mnemonic::Cmp || instruction.op0_kind() != OpKind::Register {
            continue;
        }
        let compared = instruction.op0_register().full_register();
        // A selector that zero-extends its own low part after the compare
        // (`cmp cl,18; ja; movzx ecx,cl`) is a copy of itself: the copy rule below proves it.
        let extends_itself = |at_copy: usize| source == Some(selector) && position < at_copy;
        let proves = match (copy, source) {
            (None, _) => compared == selector,
            (Some(at_copy), _) if compared == selector && !extends_itself(at_copy) => {
                position > at_copy
            }
            // The compare covers every bit the copy reads: `cmp si,N` bounds nothing of esi.
            (Some(at_copy), Some(from)) if compared == from => {
                let (low, high) = (position.min(at_copy), position.max(at_copy));
                let read = window[at_copy].op1_register().size();
                instruction.op0_register().size() >= read
                    && !window[low + 1..high].iter().any(|step| writes(step, from))
            }
            _ => false,
        };
        if proves {
            let value = usize::try_from(immediate(instruction, 1)?).ok()?;
            // "below" (`jae out` / `jb in`) proves `value` entries; "at most" proves one more.
            let below = window[position + 1..]
                .iter()
                .find(|step| step.flow_control() == iced_x86::FlowControl::ConditionalBranch)
                .is_some_and(|branch| matches!(branch.mnemonic(), Mnemonic::Jae | Mnemonic::Jb));
            return if below {
                Some(value)
            } else {
                value.checked_add(1)
            };
        }
    }
    // a `bextr` selector bounded by a compare on the same bit field (the loader's rule)
    loader::analysis::table_bit_fields::bit_field_bound(window, index)
}

/// Whether `instruction` writes the full register `register` (compares and tests do not).
fn writes(instruction: &Instruction, register: Register) -> bool {
    instruction.op0_kind() == OpKind::Register
        && instruction.op0_register().full_register() == register
        && !matches!(instruction.mnemonic(), Mnemonic::Cmp | Mnemonic::Test)
}

/// The full source register of a register-to-register `mov` of 32 or 64 bits, or of a `movzx`
/// from a register (zero extension keeps the compared register's unsigned bound).
fn copied_from(instruction: &Instruction) -> Option<Register> {
    let widths = match instruction.mnemonic() {
        Mnemonic::Mov => instruction.op0_register().size() == instruction.op1_register().size(),
        Mnemonic::Movzx => true,
        _ => false,
    };
    let copies = widths
        && instruction.op1_kind() == OpKind::Register
        && instruction.op0_register().size() >= 4;
    copies.then(|| instruction.op1_register().full_register())
}
