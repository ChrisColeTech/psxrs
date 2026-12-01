use std::collections::BTreeMap;

use iced_x86::{Mnemonic, OpKind};

use crate::DecodedFunction;
use crate::table_bound::bounded_count;
use crate::table_path::Predecessors;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JumpTable {
    pub branch: u64,
    pub table: u64,
    pub targets: Vec<u64>,
}

/// The function's jump tables. A table's arms are reached through its jump, so each table
/// found becomes a way into its targets and the search runs again until it finds no more: a
/// table in an arm may be bounded only on the path through the earlier table.
pub fn recognize_jump_tables(function: &DecodedFunction) -> Vec<JumpTable> {
    let mut predecessors = Predecessors::of(function);
    let mut out: Vec<JumpTable> = Vec::new();
    loop {
        let mut found = recognize_once(function, &predecessors);
        found.retain(|table| out.iter().all(|known| known.branch != table.branch));
        if found.is_empty() {
            return out;
        }
        for table in &found {
            predecessors.add_table(function, table);
        }
        out.extend(found);
    }
}

fn recognize_once(function: &DecodedFunction, predecessors: &Predecessors) -> Vec<JumpTable> {
    let mut out = Vec::new();
    for (index, instruction) in function.instructions.iter().enumerate() {
        if instruction.mnemonic() != Mnemonic::Jmp || instruction.op0_kind() != OpKind::Memory {
            continue;
        }
        let selector = instruction.memory_index();
        let Some(count) = bounded_count(function, index, selector, predecessors) else {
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
    out.extend(recognize_relative(function, predecessors));
    out
}

fn recognize_relative(function: &DecodedFunction, predecessors: &Predecessors) -> Vec<JumpTable> {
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
                    && let Some(count) = bounded_count(function, *load, *selector, predecessors)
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
