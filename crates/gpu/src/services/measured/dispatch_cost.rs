//! Packet returns in the same completed submits as the legacy timers. No borrowing across
//! execution: even a recursively entered direct packet gets its own stack-local parent.
pub(crate) mod before;
pub(crate) mod resolve;
mod rows;
mod scopes;
pub(crate) mod shell;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use super::{Span, Totals, with};
use crate::constants::dispatch_cost::SWITCH;
use crate::constants::opcodes::*;
pub(crate) use rows::Path;
use rows::{Key, Row};
pub(crate) use scopes::{Part, scope};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub(super) fn configure() {
    let enabled = std::env::var(SWITCH).is_ok_and(|value| value == "1");
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub(super) fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

const OPCODES: [(u8, &str); 6] = [
    (DRAW_INDEX_2, "DRAW_INDEX_2"),
    (DRAW_INDEX_OFFSET_2, "DRAW_INDEX_OFFSET_2"),
    (DRAW_INDEX_AUTO, "DRAW_INDEX_AUTO"),
    (DRAW_INDIRECT, "DRAW_INDIRECT"),
    (DRAW_INDEX_INDIRECT, "DRAW_INDEX_INDIRECT"),
    (DISPATCH_DIRECT, "DISPATCH_DIRECT"),
];

// No submit exists to own these. Independent swaps, not part of the DONE census.
static OUTSIDE: [AtomicU64; OPCODES.len()] = [const { AtomicU64::new(0) }; OPCODES.len()];

#[derive(Debug, Default)]
struct Returns {
    ok: u64,
    error: u64,
    zero_skip: u64,
}

#[derive(Debug, Default)]
pub(super) struct Group {
    shells: shell::Counts,
    packets: [Returns; OPCODES.len()],
    rows: BTreeMap<Key, Row>,
    named: usize,
    active: Option<Call>,
}

#[derive(Debug, Default)]
struct Call {
    depth: usize,
    key: Key,
    row: Row,
    classified: u128,
}

pub(super) fn submit_totals() -> Totals {
    Totals {
        dispatch: enabled().then(Box::default),
        ..Totals::default()
    }
}

impl Group {
    pub(super) fn merge(&mut self, other: &Self) {
        self.shells.merge(&other.shells);
        for (mine, next) in self.packets.iter_mut().zip(&other.packets) {
            mine.ok += next.ok;
            mine.error += next.error;
            mine.zero_skip += next.zero_skip;
        }
        for (&key, row) in &other.rows {
            self.add(key, row);
        }
    }

    /// Reuse the exact legacy own duration. A nested settle is context, never dispatch cost.
    pub(super) fn closed(&mut self, span: Span, depth: usize, own: Duration) {
        if let Some(call) = &mut self.active {
            match span {
                Span::Dispatches if depth == call.depth => call.row.own = own.as_nanos(),
                Span::WaveSettles => {
                    call.row.settles += 1;
                    call.row.settle_ns += own.as_nanos();
                }
                _ => {}
            }
        }
    }
}

fn group<T>(note: impl FnOnce(&mut Group, usize) -> T) -> Option<T> {
    with(|open| {
        let depth = open.depth;
        open.totals
            .dispatch
            .as_deref_mut()
            .map(|it| note(it, depth))
    })
    .flatten()
}

pub(super) fn packet<E>(
    opcode: u8,
    body: &[u32],
    work: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    let Some(index) = OPCODES.iter().position(|&(code, _)| code == opcode) else {
        return work();
    };
    let direct = opcode == DISPATCH_DIRECT;
    let parent = if direct {
        group(|group, depth| {
            group.active.replace(Call {
                depth,
                ..Call::default()
            })
        })
        .flatten()
    } else {
        None
    };
    let result = work();
    let counted = group(|group, _| {
        let counts = &mut group.packets[index];
        if result.is_ok() {
            counts.ok += 1;
        } else {
            counts.error += 1;
        }
        if direct && let Some(mut call) = std::mem::replace(&mut group.active, parent) {
            call.row.finish(body, result.is_ok());
            group.add(call.key, &call.row);
        }
    });
    if counted.is_none() {
        OUTSIDE[index].fetch_add(1, Ordering::Relaxed);
    }
    result
}

/// Called only at the validated indirect no-draw return, after both register writes.
pub(crate) fn zero(opcode: u8) {
    if enabled()
        && let Some(i) = OPCODES.iter().position(|&(code, _)| code == opcode)
    {
        group(|group, _| group.packets[i].zero_skip += 1);
    }
}

fn note(change: impl FnOnce(&mut Call)) {
    if enabled() {
        group(|group, _| {
            if let Some(call) = &mut group.active {
                change(call);
            }
        });
    }
}

pub(crate) fn program(hash: u64) {
    note(|call| call.key.program = rows::Program::Hash(hash));
}

pub(crate) fn path(path: Path) {
    note(|call| call.key.path = path);
}

pub(crate) fn again() {
    note(|call| call.row.again += 1);
}

pub(crate) fn lane_record(direct: u32, copied: u32) {
    note(|call| {
        call.row.records += 1;
        call.row.direct += u64::from(direct);
        call.row.copied += u64::from(copied);
    });
}

pub(super) fn append(totals: &Totals, lines: &mut Vec<String>) {
    if enabled() {
        rows::append(totals, lines);
    }
}

#[cfg(test)]
#[path = "tests/dispatch_cost.rs"]
pub(crate) mod tests;
