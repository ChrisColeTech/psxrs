//! Conservative X2 jump-table discovery retained for census compatibility.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use iced_x86::{Instruction, Mnemonic, OpKind, Register};

use super::cfg_limits::add_target;
use super::table_bounds::bound;
use crate::constants::MAX_JUMP_TABLE_ENTRIES;
use crate::formats::address;
use crate::model::{Counts, ElfImage};

pub fn conservative(
    image: &ElfImage,
    data: &[u8],
    instruction: &Instruction,
    counts: &mut Counts,
    queued: &mut BTreeSet<u64>,
    blocks: &mut VecDeque<u64>,
) {
    if !instruction.is_ip_rel_memory_operand() {
        return;
    }
    let table = instruction.ip_rel_memory_address();
    for index in 0..MAX_JUMP_TABLE_ENTRIES {
        let address_at = table.saturating_add((index * 8) as u64);
        let Ok(raw) = address::virtual_bytes(image, data, address_at, 8, "jump table") else {
            break;
        };
        let mut value = [0u8; 8];
        value.copy_from_slice(raw);
        let target = u64::from_le_bytes(value);
        if image.executable_segment(target).is_none() {
            break;
        }
        counts.jump_table_candidates += 1;
        if queued.insert(target) {
            blocks.push_back(target);
        }
    }
}

/// Where a proven table's targets go: the counts, the queued set, the block queue and the
/// path each newly queued block starts with.
pub type Found<'a> = (
    &'a mut Counts,
    &'a mut BTreeSet<u64>,
    &'a mut VecDeque<u64>,
    &'a mut BTreeMap<u64, Vec<Instruction>>,
);

/// Proves the table behind the indirect jump that ends `history` and queues its targets.
/// False when the jump has a relative table's shape but its base register was loaded off the
/// path and `base_elsewhere` does not know it: the caller asks again later
/// (`table_bases::retry`).
pub fn proven(
    image: &ElfImage,
    data: &[u8],
    history: &[Instruction],
    base_elsewhere: &dyn Fn(Register) -> Option<u64>,
    found: Found<'_>,
) -> bool {
    let Some(branch) = history.last() else {
        return true;
    };
    if branch.mnemonic() != Mnemonic::Jmp {
        return true;
    }
    if branch.op0_kind() == OpKind::Memory
        && branch.memory_index() != Register::None
        && branch.memory_index_scale() == 8
        && let Some(count) = bound(history, branch.memory_index())
    {
        let table = branch.memory_displacement64();
        if let Some(targets) = read_targets(image, data, table, count, 8, false) {
            add_targets(image, targets, history, found);
        }
        return true;
    }
    if branch.op0_kind() != OpKind::Register {
        return true;
    }
    let target = branch.op0_register();
    relative(image, data, history, target, base_elsewhere, found)
}

fn relative(
    image: &ElfImage,
    data: &[u8],
    history: &[Instruction],
    target: Register,
    base_elsewhere: &dyn Fn(Register) -> Option<u64>,
    found: Found<'_>,
) -> bool {
    let Some(add) = history
        .iter()
        .rev()
        .skip(1)
        .find(|value| value.mnemonic() == Mnemonic::Add && value.op0_register() == target)
    else {
        return true;
    };
    // `add loaded, base` (the jump register holds the loaded offset) or `add base, loaded` (it
    // holds the table base: libc memcpy at Peach Beach Splash `0x14154c0e2`,
    // `movsxd rdx,[rcx+rdx*4]; add rcx,rdx; jmp rcx`).
    let other = add.op1_register();
    let loads = |loaded: Register, base: Register| {
        history.iter().rposition(|value| {
            value.mnemonic() == Mnemonic::Movsxd
                && value.op0_register() == loaded
                && value.memory_base() == base
                && value.memory_index_scale() == 4
        })
    };
    let Some((at, base)) = loads(target, other)
        .map(|at| (at, other))
        .or_else(|| loads(other, target).map(|at| (at, target)))
    else {
        return true;
    };
    let load = &history[at];
    let lea = history.iter().rev().find(|value| is_base(value, base));
    let Some(table) = lea
        .map(Instruction::ip_rel_memory_address)
        .or_else(|| base_elsewhere(base))
    else {
        return false;
    };
    let Some(count) = bound(&history[..=at], load.memory_index()) else {
        return true;
    };
    if let Some(targets) = read_targets(image, data, table, count, 4, true) {
        add_targets(image, targets, history, found);
    }
    true
}

/// `lea base, [rip + table]`.
pub(super) fn is_base(instruction: &Instruction, base: Register) -> bool {
    instruction.mnemonic() == Mnemonic::Lea
        && instruction.op0_register() == base
        && instruction.is_ip_rel_memory_operand()
}

fn read_targets(
    image: &ElfImage,
    data: &[u8],
    table: u64,
    count: usize,
    width: usize,
    relative: bool,
) -> Option<Vec<u64>> {
    let size = count.checked_mul(width)? as u64;
    let raw = address::virtual_bytes(image, data, table, size, "proven jump table").ok()?;
    let mut targets = Vec::with_capacity(count);
    for entry in raw.chunks_exact(width) {
        let target = if relative {
            table.wrapping_add_signed(i32::from_le_bytes(entry.try_into().ok()?).into())
        } else {
            u64::from_le_bytes(entry.try_into().ok()?)
        };
        image.executable_segment(target)?;
        targets.push(target);
    }
    Some(targets)
}

/// Queues a proven table's targets. Each starts with the path that led to the jump, like the
/// two edges of a conditional branch: an arm may index a second table with a selector copied
/// before the first jump (`mov eax,esi; ...; jmp rbx` and, in the arm, `cmp esi,4; ja out;
/// lea rsi,[table]; movsxd rax,[rsi+rax*4]`: Neptunia x SK `0x140787a1b` and `0x140787eb2`).
fn add_targets(
    image: &ElfImage,
    targets: Vec<u64>,
    history: &[Instruction],
    (counts, queued, blocks, histories): Found<'_>,
) {
    for target in targets {
        counts.jump_table_candidates += 1;
        add_target(image, target, blocks, queued, histories, history);
    }
}
