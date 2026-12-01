//! A relative jump table whose base register was loaded in another block than the one that
//! indexes it: `lea rax,[rip+table]; jmp dispatch` in one arm, and in the dispatch block
//! `lea edx,[rcx-0x6a]; cmp dl,0xa; ja out; movzx edx,dl; movsxd rdx,[rax+rdx*4]; add rdx,rax;
//! jmp rdx` (the length-modifier switch of libc's `printf` in Neptunia x SK, `0x14203ad35`).
//! The path that reaches the jump need not carry the `lea`, so the table was left unproven
//! and a target only the table reaches (`0x14203ad37`, the instruction after the jump) was
//! never decoded; the translator, which reads the whole function, emitted a case for it that
//! had nowhere to go, and every thread that printed a `%l`-style number stopped there.
//! When the queue of blocks runs dry, each such jump is tried again with the nearest `lea` of
//! its base register among the instructions already decoded below it: the same choice the
//! translator makes (`translator/src/tables.rs`, the last `lea` before the load in address
//! order).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, Register};

use super::jump_tables::{is_base, proven};
use crate::constants::JUMP_TABLE_BASE_SEARCH;
use crate::formats::address;
use crate::model::{Counts, ElfImage};

/// The jumps that wait, and where a proven table's targets go.
type Late<'a> = (
    &'a mut Vec<Vec<Instruction>>,
    &'a mut Counts,
    &'a mut BTreeSet<u64>,
    &'a mut VecDeque<u64>,
);

/// The table a `lea` loads into `base` among the decoded instructions below `before`, nearest
/// first; a `ret` on the way ends the search (the function began after it).
fn base_below(
    image: &ElfImage,
    data: &[u8],
    decoded: &BTreeMap<u64, usize>,
    before: u64,
    base: Register,
) -> Option<u64> {
    let earlier = decoded.range(..before).rev().take(JUMP_TABLE_BASE_SEARCH);
    for (address, length) in earlier {
        let code = address::executable_bytes(image, data, *address)?;
        let bytes = code.get(..*length)?;
        let instruction = Decoder::with_ip(64, bytes, *address, DecoderOptions::NONE).decode();
        if instruction.mnemonic() == Mnemonic::Ret {
            return None;
        }
        if is_base(&instruction, base) {
            return Some(instruction.ip_rel_memory_address());
        }
    }
    None
}

/// Tries the waiting table jumps again; the ones proven now queue their targets.
pub fn retry(
    image: &ElfImage,
    data: &[u8],
    decoded: &BTreeMap<u64, usize>,
    (waiting, counts, queued, blocks): Late<'_>,
) {
    for history in std::mem::take(waiting) {
        let Some(first) = history.first() else {
            continue;
        };
        let before = first.ip();
        let elsewhere = |base: Register| base_below(image, data, decoded, before, base);
        let found = (&mut *counts, &mut *queued, &mut *blocks);
        proven(image, data, &history, &elsewhere, found);
    }
}
