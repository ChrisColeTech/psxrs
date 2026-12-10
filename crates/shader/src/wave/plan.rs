//! The program cut into segments, the units a wave runs between workgroup barriers.
//!
//! A segment starts at the program's start, a branch target, the instruction after a branch,
//! `s_endpgm`, `s_barrier` or an exchange, and at an LDS read. It ends with an exit:
//!
//! - `Goto`/`Branch`: on to another segment in the same superstep (a scalar branch: the
//!   condition is wave-uniform);
//! - `Yield`: after an exchange — a lane mask a scalar read may see, `v_readfirstlane_b32`,
//!   `v_readlane_b32`, `ds_append`/`ds_consume`, a whole-wave `buffer_atomic_add`
//!   (`whole_wave_add`) — whose halves are written to workgroup
//!   memory; the `Pull` segment that follows reads them back after the barrier;
//! - `Wait`: `s_barrier`, until every wave of the group has reached it or ended;
//! - `End`: `s_endpgm`, or the program running off its end.
//!
//! An LDS read segment first yields while this superstep has written the LDS
//! (`check_dirty`): the other half of the wave may have written what it reads, and only the
//! barrier makes that write visible.

use std::collections::BTreeSet;
use std::ops::Range;

use super::facts::Facts;
use crate::formats::branch_target;
use crate::model::{Class, Error, Instruction};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Exit {
    Goto(u32),
    Branch {
        at: usize,
        taken: u32,
        otherwise: u32,
    },
    Yield(u32),
    Wait(u32),
    End,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Body {
    Code(Range<usize>),
    /// The words exchanged by the instruction at this index, read back.
    Pull(usize),
}

#[derive(Clone, Debug)]
pub(super) struct Segment {
    pub body: Body,
    pub exit: Exit,
    pub check_dirty: bool,
}

pub(super) struct Plan {
    pub segments: Vec<Segment>,
}

/// MUBUF's `offen`, `idxen`, `glc` and `addr64` bits in its first dword.
const MUBUF_OFFEN: u32 = 1 << 12;
const MUBUF_IDXEN: u32 = 1 << 13;
const MUBUF_GLC: u32 = 1 << 14;
const MUBUF_ADDR64: u32 = 1 << 15;

/// Whether the instruction is a `buffer_atomic_add` that returns what it found (`glc`) at an
/// address every lane shares (no `offen`, `idxen` or `addr64`): the wave adds once and its
/// lanes find one block in lane order (D3, `emit/atomic_wave.rs`).
pub(super) fn whole_wave_add(name: &str, word: u32) -> bool {
    let per_lane = MUBUF_OFFEN | MUBUF_IDXEN | MUBUF_ADDR64;
    name == "buffer_atomic_add" && word & MUBUF_GLC != 0 && word & per_lane == 0
}

/// Whether the instruction exchanges words between the wave's halves.
pub(super) fn exchanges(facts: &Facts, index: usize) -> bool {
    let name = facts.names[index].as_str();
    whole_wave_add(name, facts.words[index])
        || (facts.full[index] && !facts.masks[index].is_empty())
        || [
            "v_readfirstlane_b32",
            "v_readlane_b32",
            "ds_append",
            "ds_consume",
        ]
        .contains(&name)
}

/// Whether a DS instruction reads LDS another lane may have written.
pub(super) fn reads_lds(instruction: &Instruction, name: &str) -> bool {
    instruction.class == Class::Ds && (name.starts_with("ds_read") || name.contains("_rtn_"))
}

impl Plan {
    pub fn of(instructions: &[Instruction], facts: &Facts) -> Result<Self, Error> {
        let count = instructions.len();
        let mut leaders = BTreeSet::from([0]);
        for (index, instruction) in instructions.iter().enumerate() {
            let name = facts.names[index].as_str();
            if let Some(target) = branch_target(instruction) {
                leaders.extend(instructions.iter().position(|it| it.offset == target));
            }
            let splits = Facts::branches(instruction)
                || name == "s_endpgm"
                || name == "s_barrier"
                || exchanges(facts, index);
            if splits {
                leaders.insert(index + 1);
            }
            if reads_lds(instruction, name) {
                leaders.insert(index);
            }
        }
        leaders.retain(|it| *it < count);
        let starts: Vec<usize> = leaders.into_iter().collect();
        let end_segment = starts.len() as u32;
        let segment_at = |index: usize| -> u32 {
            starts
                .binary_search(&index)
                .map_or(end_segment, |found| found as u32)
        };
        let mut segments = Vec::new();
        let mut pulls = Vec::new();
        for (order, &first) in starts.iter().enumerate() {
            let end = starts.get(order + 1).copied().unwrap_or(count);
            let last = end - 1;
            let instruction = &instructions[last];
            let name = facts.names[last].as_str();
            let after = segment_at(end);
            let target = branch_target(instruction).map(|it| {
                let index = instructions.iter().position(|found| found.offset == it);
                index.map_or(end_segment, segment_at)
            });
            let exit = match (name, target) {
                ("s_endpgm", _) => Exit::End,
                ("s_branch", Some(taken)) => Exit::Goto(taken),
                (_, Some(taken)) => Exit::Branch {
                    at: last,
                    taken,
                    otherwise: after,
                },
                ("s_barrier", _) => Exit::Wait(after),
                _ if exchanges(facts, last) => {
                    let pull = end_segment + 1 + pulls.len() as u32;
                    pulls.push(Segment {
                        body: Body::Pull(last),
                        exit: Exit::Goto(after),
                        check_dirty: false,
                    });
                    Exit::Yield(pull)
                }
                _ => Exit::Goto(after),
            };
            let check_dirty = reads_lds(&instructions[first], &facts.names[first]);
            segments.push(Segment {
                body: Body::Code(first..end),
                exit,
                check_dirty,
            });
        }
        segments.push(Segment {
            body: Body::Code(count..count),
            exit: Exit::End,
            check_dirty: false,
        });
        segments.extend(pulls);
        Ok(Self { segments })
    }
}
