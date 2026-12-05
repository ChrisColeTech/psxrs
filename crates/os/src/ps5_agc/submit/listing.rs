//! A command buffer's packets in order, read from their headers. Nothing is run. Each line has
//! the packet's word offset, its type and length, a `NOP`'s subtype, and all its words. The
//! register tables packets refer to are listed and kept too: a table can change after the
//! submit. Jumps are followed: each buffer one leads to is listed once, up to `JUMPS`. A packet
//! that does not fit ends its buffer's list: the words after it cannot be trusted. Last, each
//! opcode's count; "unknown opcode" is one no builder writes and the decoder has no rule for
//! (`gpu/src/constants/gfx10.rs`): a packet the title writes itself.
//!
//! reference-matched: rps5e `agc/pm4/mod.rs:10-140` (lengths, opcodes, `NOP` subtypes), AnyPS5
//! `Execution/include/Pm4Opcodes.hpp` (the jump's address and its 20-bit size in words).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::gnm_packets::read;
use crate::{Args, RegistryError};

const NOP: u32 = 0x10;
const INDIRECT_BUFFER: u32 = 0x3f;
const SIZE_BITS: u32 = 0xf_ffff;
/// The most buffers one listing follows jumps to.
const JUMPS: usize = 256;
/// A type-3 `NOP` whose count is all ones is one word long.
const ONE_WORD: u32 = 0x3fff_1000;

pub(super) struct Listing {
    pub(super) text: String,
    /// The buffer and the tables it refers to, by address.
    pub(super) memory: Vec<(u64, Vec<u32>)>,
}

/// The name of a packet's opcode, for the ones the builders write.
fn opcode_name(opcode: u32) -> &'static str {
    match opcode {
        NOP => "NOP",
        0x11 => "SET_BASE",
        0x12 => "CLEAR_STATE",
        0x13 => "INDEX_BUFFER_SIZE",
        0x15 => "DISPATCH_DIRECT",
        0x16 => "DISPATCH_INDIRECT",
        0x22 => "COND_EXEC",
        0x24 => "DRAW_INDIRECT",
        0x25 => "DRAW_INDEX_INDIRECT",
        0x26 => "INDEX_BASE",
        0x27 => "DRAW_INDEX_2",
        0x2d => "DRAW_INDEX_AUTO",
        0x2f => "NUM_INSTANCES",
        0x35 => "DRAW_INDEX_OFFSET_2",
        0x37 => "WRITE_DATA",
        0x3c => "WAIT_REG_MEM",
        INDIRECT_BUFFER => "INDIRECT_BUFFER",
        0x42 => "PFP_SYNC_ME",
        0x46 => "EVENT_WRITE",
        0x49 => "RELEASE_MEM",
        0x50 => "DMA_DATA",
        0x58 => "ACQUIRE_MEM",
        0x59 => "REWIND",
        0x63 => "SET_SH_REG_INDIRECT",
        0x64 => "SET_UCONFIG_REG_INDIRECT",
        0x69 => "SET_CONTEXT_REG",
        0x76 => "SET_SH_REG",
        0x79 => "SET_UCONFIG_REG",
        0x7a => "SET_UCONFIG_REG_INDEX",
        0x93 => "WAIT_REG_MEM64",
        0x9f => "SET_CONTEXT_REG_INDIRECT",
        _ => "unknown opcode",
    }
}

fn subtype_name(subtype: u32) -> &'static str {
    match subtype {
        0x00 => "plain",
        0x06 => "wait until safe for rendering",
        0x17 => "flip",
        0x1a => "context state",
        _ => "unknown subtype",
    }
}

/// A packet's length in words from its header, or `None` for a type 0 or 1 header.
fn length(first: u32) -> Option<usize> {
    match first >> 30 {
        2 => Some(1),
        3 if first & 0x3fff_ff00 == ONE_WORD => Some(1),
        3 => Some((first >> 16 & 0x3fff) as usize + 2),
        _ => None,
    }
}

fn line(text: &mut String, at: usize, what: &str, words: &[u32]) {
    let _ = write!(text, "{at:#06x} {what} ({})", words.len());
    for word in words {
        let _ = write!(text, " {word:08x}");
    }
    text.push('\n');
}

/// The buffer at `address` and, after it, each buffer its jumps lead to (once each, at most
/// `JUMPS` of them), then how often each opcode appeared in all of them.
pub(super) fn list(args: &dyn Args, address: u64, count: u32) -> Result<Listing, RegistryError> {
    let mut listing = Listing {
        text: String::new(),
        memory: Vec::new(),
    };
    let (mut pending, mut seen) = (vec![(address, count)], BTreeSet::new());
    let mut counts = BTreeMap::new();
    while let Some((address, count)) = pending.pop() {
        if !seen.insert(address) {
            continue;
        }
        if seen.len() > 1 {
            let _ = writeln!(listing.text, "\njumped to: {address:#x}, {count} words");
        }
        match list_one(args, address, count, &mut listing, &mut counts) {
            Ok(jumps) if seen.len() + pending.len() <= JUMPS => {
                pending.extend(jumps.into_iter().rev());
            }
            Ok(_) => {}
            Err(error) => {
                let _ = writeln!(listing.text, "not read: {error}");
            }
        }
    }
    let _ = writeln!(listing.text, "\nopcodes in {} buffers:", seen.len());
    for (opcode, times) in counts {
        let _ = writeln!(
            listing.text,
            "{opcode:#04x} {} {times}",
            opcode_name(opcode)
        );
    }
    Ok(listing)
}

/// Lists one buffer; the jumps in it (address, words).
fn list_one(
    args: &dyn Args,
    address: u64,
    count: u32,
    listing: &mut Listing,
    counts: &mut BTreeMap<u32, usize>,
) -> Result<Vec<(u64, u32)>, RegistryError> {
    let words = read(args, address, count as usize)?;
    let text = &mut listing.text;
    let mut tables = Vec::new();
    let mut jumps = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let first = words[at];
        let packet = length(first).and_then(|length| words.get(at..at + length));
        let Some(packet) = packet else {
            line(text, at, "does not fit, so the list ends here:", &[first]);
            break;
        };
        let opcode = first >> 8 & 0xff;
        let subtype = first >> 2 & 0x3f;
        let what = match (first >> 30, opcode) {
            (2, _) => "filler".to_owned(),
            (_, NOP) => format!("NOP subtype {subtype:#04x} {}", subtype_name(subtype)),
            _ => format!("{opcode:#04x} {}", opcode_name(opcode)),
        };
        line(text, at, &what, packet);
        if first >> 30 == 3 {
            *counts.entry(opcode).or_default() += 1;
        }
        if first >> 30 == 3 && opcode == INDIRECT_BUFFER && packet.len() == 4 {
            let target = u64::from(packet[1] & !3) | u64::from(packet[2] & 0xffff) << 32;
            jumps.push((target, packet[3] & SIZE_BITS));
        }
        if first >> 30 == 3 && matches!(opcode, 0x63 | 0x64 | 0x9f) && packet.len() == 5 {
            let table = u64::from(packet[1] & !3) | u64::from(packet[2]) << 32;
            match read_table(args, table, packet[4] & 0x3fff) {
                Ok(pairs) => {
                    for [register, value] in pairs.as_chunks::<2>().0 {
                        let _ = writeln!(text, "         {register:#06x} = {value:08x}");
                    }
                    tables.push((table, pairs));
                }
                Err(error) => {
                    let _ = writeln!(text, "         table not read: {error}");
                }
            }
        }
        at += packet.len();
    }
    listing.memory.push((address, words));
    listing.memory.extend(tables);
    Ok(jumps)
}

fn read_table(args: &dyn Args, address: u64, count: u32) -> Result<Vec<u32>, RegistryError> {
    match count {
        0 => Ok(Vec::new()),
        _ => read(args, address, count as usize * 2),
    }
}

#[cfg(test)]
#[path = "tests/listing.rs"]
mod tests;
