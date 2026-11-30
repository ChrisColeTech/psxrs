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

/// How far back from the instruction that uses the selector a bounding `cmp` is searched for.
const BOUND_WINDOW: usize = 6;

/// The entry count proven by a `cmp selector, imm` shortly before instruction `at` (the one that
/// indexes the table with `index`), provided nothing in between writes the selector.
fn bounded_count(function: &DecodedFunction, at: usize, index: Register) -> Option<usize> {
    let first = at.saturating_sub(BOUND_WINDOW);
    for instruction in function.instructions[first..at].iter().rev() {
        let names_selector = instruction.op0_kind() == OpKind::Register
            && instruction.op0_register().full_register() == index.full_register();
        if !names_selector {
            continue;
        }
        if instruction.mnemonic() == Mnemonic::Cmp {
            return immediate(instruction, 1).map(|value| value as usize + 1);
        }
        if instruction.mnemonic() != Mnemonic::Test {
            return None;
        }
    }
    None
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
                let target = instruction.op0_register();
                if let Some((table, selector, base, load)) = loads.get(&target)
                    && instruction.op1_register() == *base
                {
                    ready.insert(target, (*table, *selector, *load));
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
