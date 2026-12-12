//! A compute program cut at its last group barrier into two dispatches (docs/waves/DEV6-FL.md,
//! "The design this supports"). Every barrier makes the whole kernel slower, the half after
//! the last one too; with no barrier that half runs in about 60% of the time.
//!
//! **The first half** is the program up to and with that barrier, then each thread copies its
//! share of the group's shared memory to a buffer at the group's place, and the first-half
//! values the second half needs and cannot compute again (`backend/spirv/group_memory.rs`).
//! **The second half** is the whole program with no barrier: the first half's effects left
//! out (each becomes a barrier of the thread alone, which splits the values as the effect
//! did), its loops left out, the values it carries loaded from the buffer, the rest computed
//! again (`cut_rules.rs`), and every shared access made in the buffer. The shared memory it
//! reads is the state at the barrier, as on the console: no barrier follows, so no thread's
//! access there meets another's (the translator's lockstep rule, `translate/shared.rs`).
//!
//! A program whose last barrier is inside a loop, or that needs a value of more than one word
//! carried, stays one dispatch.

#[path = "cut_rules.rs"]
mod rules;

use super::liveness;
use crate::model::{Operation, Program, ShaderRegisters, ValueKind};

/// The two halves of a cut program, each with its live values.
pub(crate) struct Halves {
    pub first: (Program, Vec<bool>),
    pub second: (Program, Vec<bool>),
    /// The group's dwords of shared memory.
    pub dwords: u32,
    /// The first-half values the first dispatch carries to the second, in their order there.
    pub carried: Vec<u32>,
}

/// The value an effect splits a stretch at (`backend/spirv/loops.rs` `stretch`), if any.
pub(super) fn split(operation: &Operation) -> Option<u32> {
    match operation {
        Operation::Barrier { after, .. } => Some(*after),
        Operation::Shared { result, .. } | Operation::AtomicTexel { result, .. } => {
            result.map(|it| it.0)
        }
        Operation::StoreDword {
            update: Some(update),
            ..
        } => update.result.map(|it| it.0),
        _ => None,
    }
}

/// The program's last group barrier: its effect index and the first value after it.
fn last_barrier(program: &Program) -> Option<(usize, u32)> {
    let mut block = program.block.iter().enumerate().rev();
    block.find_map(|(index, operation)| match operation {
        Operation::Barrier {
            after, group: true, ..
        } => Some((index, *after)),
        _ => None,
    })
}

/// The program cut in two, or why it stays one dispatch.
pub(crate) fn halves(
    program: &Program,
    registers: &ShaderRegisters,
    thread_limits: bool,
) -> Result<Halves, String> {
    let dwords = registers.dispatch.map_or(0, |entry| entry.shared_dwords);
    let gds = (program.block.iter()).any(|it| matches!(it, Operation::Shared { gds: true, .. }));
    if dwords == 0 || program.draw_shared.is_some() || gds || thread_limits {
        return Err("no group memory of its own, or threads that end inside a group".into());
    }
    let (cut, after) = last_barrier(program).ok_or("no group barrier")?;
    let rest = program.block.get(cut + 1..).unwrap_or_default();
    if !rest.iter().any(|it| !matches!(it, Operation::End)) {
        return Err("nothing after its last group barrier".into());
    }
    let (start, end) = (after, cut as u32);
    for repeated in &program.loops {
        let (values, effects) = (&repeated.values, &repeated.effects);
        let across = values.start < start && start < values.end;
        if across || (effects.start <= end && end < effects.end) {
            return Err(format!(
                "its last group barrier (effect {cut}) is inside a loop"
            ));
        }
    }
    let (second, second_live) = second_half(program, cut, after);
    let carried: Vec<u32> = (second.values.iter().enumerate().take(after as usize))
        .filter(|(index, value)| {
            second_live.get(*index) == Some(&true) && value.kind == ValueKind::Carried
        })
        .map(|(index, _)| index as u32)
        .collect();
    let first = first_half(program, cut, after);
    // What the whole program needs before the barrier is what either half needs there.
    let whole = liveness::live(program);
    let mut first_live = liveness::live(&first);
    for (index, live) in first_live.iter_mut().enumerate().take(after as usize) {
        *live |= whole.get(index) == Some(&true);
    }
    for value in &carried {
        let ty = program.values.get(*value as usize).map(|it| it.ty);
        if !ty.is_some_and(rules::carriable) || first_live.get(*value as usize) != Some(&true) {
            return Err(format!("value {value} of the first half cannot be carried"));
        }
    }
    Ok(Halves {
        first: (first, first_live),
        second: (second, second_live),
        dwords,
        carried,
    })
}

/// The program to its last barrier and with it, then `End` (the copy is the emitter's).
fn first_half(program: &Program, cut: usize, after: u32) -> Program {
    let mut first = program.clone();
    first.block.truncate(cut + 1);
    first.block.push(Operation::End);
    first.loops.retain(|repeated| repeated.values.end <= after);
    first
}

/// The whole program with the first half's effects and loops left out, and each first-half
/// value it does not compute again (`cut_rules.rs`) a `Carried` one, loaded from the buffer.
fn second_half(program: &Program, cut: usize, after: u32) -> (Program, Vec<bool>) {
    let mut second = program.clone();
    for operation in second.block.iter_mut().take(cut + 1) {
        *operation = Operation::Barrier {
            after: split(operation).unwrap_or(0),
            group: false,
            shared_only: true,
        };
    }
    second
        .loops
        .retain(|repeated| repeated.values.start >= after);
    let again = rules::computed_again(program, after);
    for (value, again) in second.values.iter_mut().zip(again) {
        if !again {
            value.kind = ValueKind::Carried;
        }
    }
    let live = liveness::live(&second);
    (second, live)
}
