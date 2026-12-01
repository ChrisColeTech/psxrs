//! What the search prints for one module: counts for the evidence, and disassembly for a person.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use iced_x86::{Formatter, Instruction, IntelFormatter};
use loader::model::{ElfImage, LiftModule};

use crate::program::{Code, Next};
use crate::registers::{Exit, Exits};

const SHOWN: usize = 400;
const FROM_ENTRY: usize = 40;
const AROUND: usize = 12;

pub fn line(i: &Instruction) -> String {
    let mut text = String::new();
    IntelFormatter::new().format(i, &mut text);
    format!("    {:x}  {text}\n", i.ip())
}

pub fn around(code: &Code, ip: u64, before: usize, after: usize) -> String {
    let at = code.index(ip).unwrap_or(0);
    let end = (at + after).min(code.instructions.len());
    let shown = &code.instructions[at.saturating_sub(before)..end];
    shown.iter().map(line).collect()
}

/// The text for a person, and the counts.
pub fn registers(code: &Code, exits: &Exits) -> (String, String) {
    let mut text = String::new();
    let mut counts = String::new();
    let wanted: BTreeSet<u64> = exits.keys().map(|(_, entry, _)| *entry).collect();
    let callers = code.callers(&wanted);
    let mut totals = BTreeMap::<Exit, (usize, BTreeSet<u64>)>::new();
    for ((exit, entry, ip), changed) in exits {
        let total = totals.entry(*exit).or_default();
        total.0 += 1;
        total.1.insert(*entry);
        let none = Vec::new();
        let callers = callers.get(entry).unwrap_or(&none);
        let first: Vec<_> = callers.iter().take(4).map(|c| format!("{c:x}")).collect();
        writeln!(
            text,
            "{exit:?} entry={entry:x} at={ip:x} changed={changed:x?} callers={} [{}]",
            callers.len(),
            first.join(",")
        )
        .unwrap();
        if *exit <= Exit::StackSwitch && total.0 <= SHOWN {
            text += &around(code, *entry, 0, FROM_ENTRY);
            text += "    ...\n";
            text += &around(code, *ip, AROUND, 2);
        }
    }
    for (exit, (count, entries)) in totals {
        let entries = entries.len();
        writeln!(counts, "  {exit:?}: {count} places, {entries} entries").unwrap();
    }
    (text, counts)
}

/// The data slots the shown instructions read: the file's value, and any relocation over it.
pub fn slots(module: &LiftModule, image: &ElfImage, addresses: &str) -> String {
    let mut text = String::new();
    let shown = addresses
        .split(',')
        .map(|a| u64::from_str_radix(a, 16).unwrap());
    for slot in shown {
        let at = slot.wrapping_sub(module.image_base) as usize;
        let bytes = at.checked_add(8).and_then(|end| module.image.get(at..end));
        let mut relocations = image.dynamic.relocations.iter();
        let relocation = relocations.find(|r| r.offset == slot);
        let symbol = relocation.and_then(|r| image.dynamic.symbols.get(r.symbol as usize));
        writeln!(
            text,
            "Slot {slot:x} file={bytes:x?} {relocation:x?} {symbol:x?}"
        )
        .unwrap();
    }
    text
}

/// The instructions from each address, when a person asks for them.
pub fn shown(code: &Code, addresses: &str) -> String {
    let mut text = String::new();
    for address in addresses.split(',') {
        let ip = u64::from_str_radix(address, 16).unwrap();
        if code.index(ip).is_some() {
            writeln!(text, "Shown {ip:x}").unwrap();
            text += &around(code, ip, AROUND, FROM_ENTRY);
        }
    }
    text
}

/// The same for the flags.
pub fn flags(code: &Code) -> (String, String) {
    let mut text = String::new();
    let (mut calls, mut direct, mut indirect, mut undecided) = (0, 0, 0, 0);
    for i in &code.instructions {
        let Next::Call(target) = code.next(i) else {
            continue;
        };
        if target == Some(i.next_ip()) || !code.returns_from(i, target) {
            continue;
        }
        calls += 1;
        let (reads, unknown) = crate::flags::reads(code, i.next_ip());
        undecided += usize::from(unknown);
        if reads.is_empty() {
            continue;
        }
        *(if target.is_some() {
            &mut direct
        } else {
            &mut indirect
        }) += 1;
        writeln!(
            text,
            "FlagsAfterCall call={:x} callee={target:x?} reads={reads:x?}",
            i.ip()
        )
        .unwrap();
        if direct + indirect <= SHOWN {
            text += &around(code, i.ip(), 4, 8);
            if let Some(target) = target {
                text += "    callee\n";
                text += &around(code, target, 0, AROUND);
            }
        }
    }
    let (mut at_entry, mut entry_undecided) = (0, 0);
    for entry in &code.entries {
        let (reads, unknown) = crate::flags::reads(code, *entry);
        entry_undecided += usize::from(unknown);
        if !reads.is_empty() {
            at_entry += 1;
            writeln!(text, "FlagsAtEntry entry={entry:x} reads={reads:x?}").unwrap();
            if at_entry <= SHOWN {
                text += &around(code, *entry, 2, AROUND);
            }
        }
    }
    let direction = code.direction_writers();
    for ip in direction.iter().take(SHOWN) {
        writeln!(text, "DirectionFlag at={ip:x}").unwrap();
        text += &around(code, *ip, AROUND, AROUND);
    }
    let counts = format!(
        "  calls={calls} flags read after: direct={direct} indirect={indirect}; \
         left through an indirect jump unwritten={undecided}\n  \
         flags read at entry={at_entry}, unwritten at an indirect jump={entry_undecided}; \
         direction flag writers={}\n",
        direction.len()
    );
    (text, counts)
}
