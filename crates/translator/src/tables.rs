use std::collections::BTreeMap;

use iced_x86::{Mnemonic, OpKind, Register};

use crate::DecodedFunction;
use crate::operand::immediate;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JumpTable {
    pub branch: u64,
    pub table: u64,
    pub targets: Vec<u64>,
}

pub fn recognize_jump_tables(function: &DecodedFunction) -> Vec<JumpTable> {
    let mut out = Vec::new();
    for (index, instruction) in function.instructions.iter().enumerate() {
        if instruction.mnemonic() != Mnemonic::Jmp || instruction.op0_kind() != OpKind::Memory {
            continue;
        }
        let Some(count) = bounded_count(function, index, instruction.memory_index()) else {
            continue;
        };
        let table = if instruction.is_ip_rel_memory_operand() {
            instruction.ip_rel_memory_address()
        } else {
            instruction.memory_displacement64()
        };
        let width = instruction.memory_size().size();
        if width != 8 || instruction.memory_index_scale() != 8 {
            continue;
        }
        if let Some(targets) = read_targets(function, table, count, false) {
            out.push(JumpTable {
                branch: instruction.ip(),
                table,
                targets,
            });
        }
    }
    out.extend(recognize_relative(function));
    out
}

/// The entry count proven by a `cmp reg, imm` on the path into instruction `at` (the one that
/// indexes the table with `index`; [`crate::table_path`]). The compared register is the selector
/// itself, compared after its last write, or the source of a `mov selector, source` copy that
/// neither side overwrote in between (`mov ecx,esi; cmp esi,16; ja ...; movsxd rcx,[rax+rcx*4]`).
fn bounded_count(function: &DecodedFunction, at: usize, index: Register) -> Option<usize> {
    let path = crate::table_path::path_before(function, at);
    let window = path.as_slice();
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
fn writes(instruction: &iced_x86::Instruction, register: Register) -> bool {
    instruction.op0_kind() == OpKind::Register
        && instruction.op0_register().full_register() == register
        && !matches!(instruction.mnemonic(), Mnemonic::Cmp | Mnemonic::Test)
}

/// The full source register of a register-to-register `mov` of 32 or 64 bits, or of a `movzx`
/// from a register (zero extension keeps the compared register's unsigned bound).
fn copied_from(instruction: &iced_x86::Instruction) -> Option<Register> {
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

fn recognize_relative(function: &DecodedFunction) -> Vec<JumpTable> {
    let mut bases = BTreeMap::new();
    let mut loads = BTreeMap::new();
    let mut ready = BTreeMap::new();
    let mut out = Vec::new();
    for (index, instruction) in function.instructions.iter().enumerate() {
        match instruction.mnemonic() {
            Mnemonic::Lea if instruction.is_ip_rel_memory_operand() => {
                bases.insert(
                    instruction.op0_register(),
                    instruction.ip_rel_memory_address(),
                );
            }
            Mnemonic::Movsxd if instruction.op1_kind() == OpKind::Memory => {
                let base = instruction.memory_base();
                if let Some(table) = bases.get(&base) {
                    loads.insert(
                        instruction.op0_register(),
                        (*table, instruction.memory_index(), base, index),
                    );
                }
            }
            Mnemonic::Add
                if instruction.op0_kind() == OpKind::Register
                    && instruction.op1_kind() == OpKind::Register =>
            {
                // `add loaded, base` or `add base, loaded` (libc memcpy at Peach Beach Splash
                // `0x14154c0e2`: `movsxd rdx,[rcx+rdx*4]; add rcx,rdx; jmp rcx`).
                let target = instruction.op0_register();
                let other = instruction.op1_register();
                let entry = match (loads.get(&target), loads.get(&other)) {
                    (Some(load), _) if load.2 == other => Some(*load),
                    (_, Some(load)) if load.2 == target => Some(*load),
                    _ => None,
                };
                if let Some((table, selector, _, load)) = entry {
                    ready.insert(target, (table, selector, load));
                }
            }
            Mnemonic::Jmp if instruction.op0_kind() == OpKind::Register => {
                let reg = instruction.op0_register();
                if let Some((table, selector, load)) = ready.get(&reg)
                    && let Some(count) = bounded_count(function, *load, *selector)
                    && let Some(targets) = read_targets(function, *table, count, true)
                {
                    out.push(JumpTable {
                        branch: instruction.ip(),
                        table: *table,
                        targets,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

fn read_targets(
    function: &DecodedFunction,
    table: u64,
    count: usize,
    relative: bool,
) -> Option<Vec<u64>> {
    if count == 0 || count > 4096 {
        return None;
    }
    let width = if relative { 4 } else { 8 };
    let start = usize::try_from(table.checked_sub(function.image_base)?).ok()?;
    let end = start.checked_add(count.checked_mul(width)?)?;
    let bytes = function.image.get(start..end)?;
    let mut targets = Vec::with_capacity(count);
    for entry in bytes.chunks_exact(width) {
        let target = if relative {
            let value = i32::from_le_bytes(entry.try_into().ok()?);
            table.wrapping_add_signed(value.into())
        } else {
            u64::from_le_bytes(entry.try_into().ok()?)
        };
        targets.push(target);
    }
    Some(targets)
}
