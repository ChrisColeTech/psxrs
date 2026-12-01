//! Table jumps the path that first reached them does not prove, looked at again in their whole
//! function each time the queue of blocks runs dry:
//! - the base register was loaded in another block (libc's `printf` in Neptunia x SK,
//!   `0x14203ad35`: `lea rax,[rip+table]; jmp dispatch`), often before a loop (GTA VI
//!   `0x14006b290`). It is proven when every definition that reaches the load is the same
//!   `lea`, and not when two load different tables; when a definition is something else (a
//!   spilled base read back), the nearest `lea` of the register below the jump is used;
//! - the bound is on another path, or more than `JUMP_TABLE_HISTORY` instructions before the
//!   jump though not before the load (GTA VI `0x1407c6114`);
//! - the load is further back on a line of code with one way in (GTA VI `0x14173dc97`).

use std::collections::{BTreeMap, BTreeSet};

use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, Register};

use super::cfg_limits::Discovery;
use super::jump_tables::{absolute, read_table, relative, table_of};
use super::table_bounds::bound;
use super::table_view::{Base, View};
use crate::constants::{JUMP_TABLE_BASE_SEARCH, JUMP_TABLE_HISTORY, JUMP_TABLE_SETUP};
use crate::formats::address;
use crate::model::{ElfImage, LiftTable};

/// What proves how many entries a table has.
#[derive(Clone, Copy, PartialEq)]
enum Evidence {
    /// A compare on a path into the load.
    Compare,
    /// Its entries run on to the next table (`table_extent`).
    NextTable,
    /// Its entries run on until one leaves the function or the code (`table_extent`).
    Function,
}

/// The table a `lea` loads into `base` among the decoded instructions below `before`, nearest
/// first; a `ret` on the way ends the search (the function began after it).
fn base_below(
    image: &ElfImage,
    data: &[u8],
    decoded: &BTreeMap<u64, usize>,
    before: u64,
    base: Register,
) -> Option<u64> {
    // As far below the jump as the search reached when it began below the path's first
    // instruction (Burst Re:Newal `0x14007d76e`: its `lea` is 259 instructions below the jump).
    let reach = JUMP_TABLE_BASE_SEARCH + JUMP_TABLE_HISTORY;
    let earlier = decoded.range(..before).rev().take(reach);
    for (address, length) in earlier {
        let code = address::executable_bytes(image, data, *address)?;
        let bytes = code.get(..*length)?;
        let instruction = Decoder::with_ip(64, bytes, *address, DecoderOptions::NONE).decode();
        if instruction.mnemonic() == Mnemonic::Ret {
            return None;
        }
        if let Some(table) = table_of(&instruction, base) {
            return Some(table);
        }
    }
    None
}

/// Tries the waiting table jumps again; the ones proven now queue their targets, the others
/// wait for more code. Each kind of evidence is used only when the ones before it led to no
/// new code.
pub fn retry(
    code: (&ElfImage, &[u8]),
    decoded: &BTreeMap<u64, usize>,
    functions: &BTreeSet<u64>,
    waiting: &mut BTreeMap<u64, Vec<Instruction>>,
    found: &mut Discovery,
) {
    for evidence in [Evidence::Compare, Evidence::NextTable, Evidence::Function] {
        try_all(code, decoded, functions, waiting, (&mut *found, evidence));
        if !found.blocks.is_empty() {
            return;
        }
    }
}

fn try_all(
    (image, data): (&ElfImage, &[u8]),
    decoded: &BTreeMap<u64, usize>,
    functions: &BTreeSet<u64>,
    waiting: &mut BTreeMap<u64, Vec<Instruction>>,
    (found, evidence): (&mut Discovery, Evidence),
) {
    let mut view: Option<((u64, u64), View)> = None;
    waiting.retain(|&jump, history| {
        // One at a time: the code of one may load the table that ends another.
        if evidence == Evidence::Function && !found.blocks.is_empty() {
            return true;
        }
        let range = around(image, functions, jump);
        if view.as_ref().is_none_or(|(known, _)| *known != range) {
            let fresh = View::new((image, data), decoded, range, &found.tables);
            view = Some((range, fresh));
        }
        let known = (decoded, &found.loaded);
        let table = view
            .as_ref()
            .and_then(|(_, view)| search((image, data), known, view, (jump, evidence)));
        let Some(table) = table else {
            return true;
        };
        found.add_table(image, table, history);
        false
    });
}

/// From the function root at or below `jump` to the next one, inside the segment.
fn around(image: &ElfImage, functions: &BTreeSet<u64>, jump: u64) -> (u64, u64) {
    let (low, high) = image
        .executable_segment(jump)
        .map_or((jump, jump), |segment| {
            (segment.address, segment.address + segment.file_size)
        });
    let start = functions.range(low..=jump).next_back().copied();
    let end = functions
        .range(jump + 1..high.max(jump + 1))
        .next()
        .copied();
    (start.unwrap_or(low), end.unwrap_or(high))
}

fn search(
    (image, data): (&ElfImage, &[u8]),
    (decoded, loaded): (&BTreeMap<u64, usize>, &BTreeSet<u64>),
    view: &View,
    (jump, evidence): (u64, Evidence),
) -> Option<LiftTable> {
    let at = view.index_of(jump)?;
    let branch = &view.instructions[at];
    let bounded = |load: usize, selector: Register| {
        view.paths(load)
            .iter()
            .find_map(|path| bound(path, selector))
    };
    if let Some(selector) = absolute(branch) {
        let count = bounded(at, selector)?;
        return read_table(image, data, branch, count, branch.memory_displacement64());
    }
    let line = view.straight(at, JUMP_TABLE_SETUP);
    let steps: Vec<Instruction> = line.iter().map(|at| view.instructions[*at]).collect();
    let (position, base) = relative(&steps)?;
    let load = line[position];
    let base_found = view.base(load, base);
    if evidence != Evidence::Compare {
        let Base::Table(table) = base_found else {
            return None;
        };
        let code = (image, data);
        let (count, ended) = super::table_extent::entries(code, decoded, loaded, (jump, table))?;
        return (ended || evidence == Evidence::Function)
            .then(|| read_table(image, data, branch, count, table))?;
    }
    let count = bounded(load, view.instructions[load].memory_index())?;
    let table = match base_found {
        Base::Table(table) => table,
        Base::Several => return None,
        Base::Unknown => base_below(image, data, decoded, jump, base)?,
    };
    read_table(image, data, branch, count, table)
}
