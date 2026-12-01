//! Jump tables: the conservative X2 discovery retained for census compatibility, and the proof
//! of a bounded table on the path that reaches its jump. What the path alone cannot prove is
//! looked for in the whole function later (`table_search`).

use iced_x86::{Instruction, Mnemonic, OpKind, Register};

use super::cfg_limits::Discovery;
use super::table_bounds::bound;
use super::table_compare::writes;
use crate::constants::MAX_JUMP_TABLE_ENTRIES;
use crate::formats::address;
use crate::model::{ElfImage, LiftTable};

pub fn conservative(
    image: &ElfImage,
    data: &[u8],
    instruction: &Instruction,
    found: &mut Discovery,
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
        found.counts.jump_table_candidates += 1;
        found.add_target(image, target, &[]);
    }
}

/// The table behind the indirect jump that ends `history`, when the path alone proves it.
pub fn proven(image: &ElfImage, data: &[u8], history: &[Instruction]) -> Option<LiftTable> {
    let branch = history.last()?;
    if let Some(selector) = absolute(branch) {
        let count = bound(history, selector)?;
        return read_table(image, data, branch, count, branch.memory_displacement64());
    }
    let (at, base) = relative(history)?;
    let set = history[..at].iter().rposition(|step| writes(step, base))?;
    let table = table_of(&history[set], base)?;
    let count = bound(&history[..=at], history[at].memory_index())?;
    read_table(image, data, branch, count, table)
}

/// Whether the jump that ends `history` can still be a table's: `jmp [table+selector*8]`, or a
/// `jmp reg` whose register was last written by an `add` or before the path begins. Any other
/// write (`mov rax,[rax+0x28]; ...; jmp rax`, a virtual tail call) is the end of the search.
pub fn may_be_table(history: &[Instruction]) -> bool {
    let Some((branch, before)) = history.split_last() else {
        return false;
    };
    if absolute(branch).is_some() {
        return true;
    }
    branch.op0_kind() == OpKind::Register
        && before
            .iter()
            .rev()
            .find(|step| writes(step, branch.op0_register().full_register()))
            .is_none_or(|step| step.mnemonic() == Mnemonic::Add)
}

/// The selector of `jmp [table+selector*8]`.
pub(super) fn absolute(branch: &Instruction) -> Option<Register> {
    (branch.mnemonic() == Mnemonic::Jmp
        && branch.op0_kind() == OpKind::Memory
        && branch.memory_base() == Register::None
        && branch.memory_index() != Register::None
        && branch.memory_index_scale() == 8)
        .then(|| branch.memory_index())
}

/// Where `history` loads the offset its last instruction, `jmp reg`, adds to a table base, and
/// the base register. Each register's last write is the one that counts.
pub(super) fn relative(history: &[Instruction]) -> Option<(usize, Register)> {
    let (branch, before) = history.split_last()?;
    if branch.mnemonic() != Mnemonic::Jmp || branch.op0_kind() != OpKind::Register {
        return None;
    }
    let target = branch.op0_register();
    let last = |end: usize, register: Register| {
        before[..end]
            .iter()
            .rposition(|step| writes(step, register.full_register()))
    };
    let add_at = last(before.len(), target)?;
    let add = &before[add_at];
    if add.mnemonic() != Mnemonic::Add
        || add.op0_register() != target
        || add.op1_kind() != OpKind::Register
    {
        return None;
    }
    // `add loaded, base` (the jump register holds the loaded offset) or `add base, loaded` (it
    // holds the table base: libc memcpy at Peach Beach Splash `0x14154c0e2`,
    // `movsxd rdx,[rcx+rdx*4]; add rcx,rdx; jmp rcx`).
    let other = add.op1_register();
    let loads = |loaded: Register, base: Register| {
        let at = last(add_at, loaded)?;
        let load = &before[at];
        let kept = last(add_at, base).is_none_or(|write| write < at);
        (load.mnemonic() == Mnemonic::Movsxd
            && load.op0_register() == loaded
            && load.memory_base() == base
            && load.memory_index_scale() == 4
            && kept)
            .then_some((at, base))
    };
    loads(target, other).or_else(|| loads(other, target))
}

/// The table of `lea base, [rip + table]`.
pub(super) fn table_of(instruction: &Instruction, base: Register) -> Option<u64> {
    (instruction.mnemonic() == Mnemonic::Lea
        && instruction.op0_register() == base
        && instruction.is_ip_rel_memory_operand())
    .then(|| instruction.ip_rel_memory_address())
}

/// Reads the table of `branch`: 8-byte addresses when it is absolute, otherwise 4-byte offsets
/// from the table. None unless every entry is executable.
pub(super) fn read_table(
    image: &ElfImage,
    data: &[u8],
    branch: &Instruction,
    count: usize,
    table: u64,
) -> Option<LiftTable> {
    let width = if absolute(branch).is_some() { 8 } else { 4 };
    let size = count.checked_mul(width)? as u64;
    let raw = address::virtual_bytes(image, data, table, size, "proven jump table").ok()?;
    let mut targets = Vec::with_capacity(count);
    for entry in raw.chunks_exact(width) {
        let target = if width == 4 {
            table.wrapping_add_signed(i32::from_le_bytes(entry.try_into().ok()?).into())
        } else {
            u64::from_le_bytes(entry.try_into().ok()?)
        };
        image.executable_segment(target)?;
        targets.push(target);
    }
    Some(LiftTable {
        jump: branch.ip(),
        table,
        entry_bytes: width as u64,
        targets,
    })
}
