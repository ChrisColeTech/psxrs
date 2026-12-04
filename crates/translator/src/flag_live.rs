//! Flag liveness (LIFT-SPEED item 1). A backward pass over a function's instructions finds which
//! status flags each flag-setting instruction leaves for a later reader. One whose earlier flags
//! nobody reads after it does not work them out (`lx_flags_new`); one whose own flags nobody reads
//! records nothing (`lx_flags_none`). Anything this pass does not understand reads every flag.
//!
//! Calls and returns: the SysV ABI (x86-64 psABI 3.2.1) gives the status flags no role in the
//! calling sequence and does not preserve them across a call, so by default a call or return reads
//! no flag and a call leaves none defined. `EmitOptions::exact_flags` keeps the old behaviour:
//! every call and return publishes every flag, as before this pass.

use std::collections::BTreeMap;

use crate::flag_scan::{condition_reads, scan};
use crate::flags::ALL;
use crate::lower::Lowered;
use crate::{DecodedFunction, JumpTable};

/// How one instruction uses the flags.
struct Use {
    /// Flags it reads before it writes any.
    reads: u64,
    /// Flags it writes without reading them first.
    kills: u64,
    /// The flags one `lx_flags(&F,…)` call defines, when that call is all it does with them.
    record: Option<u64>,
    /// Where it can go next inside the function.
    next: Vec<usize>,
    /// Flags read after it on a way out of the function (its end, which publishes them all).
    out: u64,
}

/// How each instruction's `lx_flags` call is emitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Record {
    /// As always: the earlier flags are worked out first.
    Full,
    /// The earlier flags are dead after it: only its own are recorded.
    New,
    /// None of its flags is read: nothing is recorded.
    None,
}

fn uses(
    function: &DecodedFunction,
    lowered: &[Lowered],
    tables: &BTreeMap<u64, JumpTable>,
    exact: bool,
) -> Vec<Use> {
    let index: BTreeMap<u64, usize> = function
        .instructions
        .iter()
        .enumerate()
        .map(|(at, instruction)| (instruction.ip(), at))
        .collect();
    let inside = |target: u64| index.get(&target).copied();
    let all_reads = |reads: u64, other: bool| if other { ALL } else { reads };
    function
        .instructions
        .iter()
        .zip(lowered)
        .map(|(instruction, lowered)| {
            let fall = inside(instruction.next_ip());
            // Leaving the function by its end publishes every flag (`emit_function`).
            let fall_reads = if fall.is_none() { ALL } else { 0 };
            let call = |exit_reads: u64| Use {
                reads: if exact { ALL } else { exit_reads },
                kills: if exact { 0 } else { ALL },
                record: None,
                next: fall.into_iter().collect(),
                out: fall_reads,
            };
            match lowered {
                Lowered::Code(code) => {
                    let (reads, record, other) = scan(code);
                    Use {
                        reads: all_reads(reads, other),
                        kills: record.unwrap_or(0),
                        record,
                        next: fall.into_iter().collect(),
                        out: fall_reads,
                    }
                }
                Lowered::Stop(_) | Lowered::Unsupported(..) => Use {
                    reads: ALL,
                    kills: 0,
                    record: None,
                    next: Vec::new(),
                    out: 0,
                },
                Lowered::Branch { condition, target } => {
                    let mut reads = condition.map_or(0, condition_reads);
                    let mut next = Vec::new();
                    match inside(*target) {
                        Some(at) => next.push(at),
                        None => reads = ALL,
                    }
                    if condition.is_some() {
                        next.extend(fall);
                        reads |= fall_reads;
                    }
                    Use {
                        reads,
                        kills: 0,
                        record: None,
                        next,
                        out: 0,
                    }
                }
                Lowered::ExpressionBranch { expression, target } => {
                    let (reads, _, other) = scan(expression);
                    let mut reads = all_reads(reads, other) | fall_reads;
                    let mut next: Vec<usize> = fall.into_iter().collect();
                    match inside(*target) {
                        Some(at) => next.push(at),
                        None => reads = ALL,
                    }
                    Use {
                        reads,
                        kills: 0,
                        record: None,
                        next,
                        out: 0,
                    }
                }
                Lowered::Call(_) | Lowered::IndirectCall(_) => call(0),
                Lowered::Return(_) => Use {
                    next: Vec::new(),
                    out: 0,
                    ..call(0)
                },
                Lowered::IndirectJump(_) => Use {
                    // A value outside the table leaves the function.
                    reads: ALL,
                    kills: 0,
                    record: None,
                    next: tables
                        .get(&instruction.ip())
                        .map(|table| table.targets.iter().filter_map(|t| inside(*t)).collect())
                        .unwrap_or_default(),
                    out: 0,
                },
            }
        })
        .collect()
}

/// For each instruction, how its `lx_flags` call is emitted.
pub fn records(
    function: &DecodedFunction,
    lowered: &[Lowered],
    tables: &BTreeMap<u64, JumpTable>,
    exact: bool,
) -> Vec<Record> {
    let uses = uses(function, lowered, tables, exact);
    let count = uses.len();
    let mut live_in = vec![0u64; count];
    let live_out = |live_in: &[u64], at: usize| -> u64 {
        (uses[at].next.iter()).fold(uses[at].out, |live, next| live | live_in[*next])
    };
    let mut changed = true;
    while changed {
        changed = false;
        for at in (0..count).rev() {
            let value = uses[at].reads | (live_out(&live_in, at) & !uses[at].kills);
            if value != live_in[at] {
                live_in[at] = value;
                changed = true;
            }
        }
    }
    (0..count)
        .map(|at| match uses[at].record {
            None => Record::Full,
            Some(defined) => {
                let out = live_out(&live_in, at);
                if out & defined == 0 {
                    Record::None
                } else if out & ALL & !defined == 0 {
                    Record::New
                } else {
                    Record::Full
                }
            }
        })
        .collect()
}

/// `code` with its `lx_flags` call emitted as `record` says.
pub fn apply(code: String, record: Record) -> String {
    match record {
        Record::Full => code,
        Record::New => code.replacen("lx_flags(&F,", "lx_flags_new(&F,", 1),
        Record::None => code.replacen("lx_flags(&F,", "lx_flags_none(&F,", 1),
    }
}
