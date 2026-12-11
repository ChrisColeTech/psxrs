//! Evaluates a compute module's IR for every thread of one group at once, as the device runs
//! it: `Subgroup` over the 32 threads of a subgroup (`AnyInWave` over the two of a wave of 64,
//! `AnyInGroup` over the group), `SubgroupLane` the thread's place in its subgroup. A loop
//! turns for the whole group at once (its `again` must be the same in every thread, as the
//! translator's check requires; its effects are not evaluated). Gives each thread's dword
//! stores by byte offset. For the branches the translator turns into votes (`gfx10_vccz`).

use std::collections::BTreeMap;

use shader::{Input, Operation, Program, SubgroupOp, ValueKind};

const SUBGROUP: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Value {
    None,
    Word(u32),
    Bit(bool),
}

pub(super) fn word(value: Value) -> u32 {
    match value {
        Value::Word(word) => word,
        other => panic!("{other:?}"),
    }
}

pub(super) fn bit(value: Value) -> bool {
    match value {
        Value::Bit(bit) => bit,
        other => panic!("{other:?}"),
    }
}

/// Where one lane is its wave (`evaluator.rs`, as a pixel or vertex program takes its subgroup
/// for its wave: `translate/kept_words/wave_follow.rs`), the value a subgroup operation or a
/// shuffle gives: the lane's own.
pub fn one_lane(kind: &ValueKind) -> Option<shader::ValueId> {
    match kind {
        ValueKind::Subgroup(_, value) | ValueKind::Shuffle { value, .. } => Some(*value),
        _ => None,
    }
}

/// Each thread's stores, by byte offset, for a group of `threads` along x and `user` data.
pub fn stores(program: &Program, threads: usize, user: &[u32]) -> Vec<BTreeMap<u32, u32>> {
    stores_in_waves(program, threads, user, 2 * SUBGROUP)
}

/// As `stores`, in waves of `wave` threads (which a lane read counts in).
pub fn stores_in_waves(
    program: &Program,
    threads: usize,
    user: &[u32],
    wave: usize,
) -> Vec<BTreeMap<u32, u32>> {
    let mut values = vec![vec![Value::None; program.values.len()]; threads];
    assert!(program.loops.iter().all(|body| body.effects.is_empty()));
    run(
        program,
        (threads, user, wave),
        &mut values,
        (0, program.values.len(), None),
    );
    let mut stored = vec![BTreeMap::new(); threads];
    for operation in &program.block {
        let Operation::StoreDword {
            byte_offset,
            value,
            guard,
            update: None,
            ..
        } = operation
        else {
            continue;
        };
        for (thread, found) in stored.iter_mut().enumerate() {
            let on = guard.is_none_or(|guard| bit(values[thread][guard.0 as usize]));
            if on {
                let place = word(values[thread][byte_offset.0 as usize]);
                found.insert(place, word(values[thread][value.0 as usize]));
            }
        }
    }
    stored
}

/// Evaluates the values `start..end` for every thread in order, and each loop that starts in
/// them turn by turn: the threads turn it together (`again` must be the same in all of them),
/// each loop variable taking its next value between turns.
fn run(
    program: &Program,
    (threads, user, wave): (usize, &[u32], usize),
    values: &mut [Vec<Value>],
    (start, end, inside): (usize, usize, Option<usize>),
) {
    let mut next = start;
    while next < end {
        let starts = |index: &usize| program.loops[*index].values.start as usize == next;
        let outer = (0..program.loops.len())
            .filter(|index| Some(*index) != inside && starts(index))
            .filter(|index| program.loops[*index].values.end as usize <= end)
            .max_by_key(|index| program.loops[*index].values.end);
        let Some(index) = outer else {
            compute(program, (threads, user, wave), values, (next, &[]));
            next += 1;
            continue;
        };
        let body = &program.loops[index];
        for carry in &body.carried {
            for row in values.iter_mut() {
                row[carry.variable.0 as usize] = row[carry.initial.0 as usize];
            }
        }
        loop {
            let (first, last) = (body.values.start as usize, body.values.end as usize);
            run(
                program,
                (threads, user, wave),
                values,
                (first, last, Some(index)),
            );
            let again: Vec<bool> = values
                .iter()
                .map(|row| bit(row[body.again.0 as usize]))
                .collect();
            assert!(
                again.iter().all(|it| *it == again[0]),
                "the loop turns unevenly"
            );
            if !again[0] {
                break;
            }
            for row in values.iter_mut() {
                let held: Vec<Value> = body
                    .carried
                    .iter()
                    .map(|it| row[it.next.0 as usize])
                    .collect();
                for (carry, value) in body.carried.iter().zip(held) {
                    row[carry.variable.0 as usize] = value;
                }
            }
        }
        next = body.values.end as usize;
    }
}

/// Value `index` for every thread (`shared`: the group's shared memory, by dword).
pub(super) fn compute(
    program: &Program,
    (threads, user, wave): (usize, &[u32], usize),
    values: &mut [Vec<Value>],
    (index, shared): (usize, &[u32]),
) {
    let value = &program.values[index];
    if value.kind == ValueKind::Carried {
        return;
    }
    {
        let operand = |thread: usize, at: usize| values[thread][at];
        let mut row = Vec::with_capacity(threads);
        for thread in 0..threads {
            let at = |id: shader::ValueId| operand(thread, id.0 as usize);
            row.push(match &value.kind {
                ValueKind::Constant(word) => Value::Word(*word),
                ValueKind::Flag(bit) => Value::Bit(*bit),
                ValueKind::Input(Input::ThreadId(0)) => Value::Word(thread as u32),
                ValueKind::Input(Input::ThreadId(_) | Input::GroupId(_)) => Value::Word(0),
                ValueKind::Input(Input::SubgroupLane) => Value::Word((thread % SUBGROUP) as u32),
                ValueKind::UserData(register) => Value::Word(user[usize::from(*register)]),
                ValueKind::Binary { op, left, right } => {
                    let (left, right) = (word(at(*left)), word(at(*right)));
                    Value::Word(op.evaluate(left, right).expect("an exact operation"))
                }
                ValueKind::Compare {
                    domain,
                    mask,
                    left,
                    right,
                } => Value::Bit(domain.compare(*mask, word(at(*left)), word(at(*right)))),
                ValueKind::Logic { op, left, right } => {
                    Value::Bit(op.evaluate(bit(at(*left)), bit(at(*right))))
                }
                ValueKind::LogicNot { value } => Value::Bit(!bit(at(*value))),
                ValueKind::Select {
                    condition,
                    if_true,
                    if_false,
                } => at(if bit(at(*condition)) {
                    *if_true
                } else {
                    *if_false
                }),
                ValueKind::Unary { op, value } => {
                    Value::Word(op.evaluate(word(at(*value))).expect("an exact operation"))
                }
                ValueKind::Subgroup(SubgroupOp::Lane(lane), given) => {
                    let first = thread / wave * wave;
                    operand(first + usize::from(*lane), given.0 as usize)
                }
                // The words of the subgroup's 32 threads, ORed.
                ValueKind::Subgroup(SubgroupOp::Or, given) => {
                    let first = thread / SUBGROUP * SUBGROUP;
                    let words =
                        (first..first + SUBGROUP).map(|other| operand(other, given.0 as usize));
                    Value::Word(words.fold(0, |all, it| all | word(it)))
                }
                ValueKind::Subgroup(op, given) => {
                    let width = match op {
                        SubgroupOp::Any => SUBGROUP,
                        SubgroupOp::AnyInWave => 2 * SUBGROUP,
                        SubgroupOp::AnyInGroup => threads,
                        other => panic!("{other:?}"),
                    };
                    let first = thread / width * width;
                    let any =
                        (first..first + width).any(|other| bit(operand(other, given.0 as usize)));
                    Value::Bit(any)
                }
                ValueKind::SharedWord { dword } => {
                    let place = word(at(*dword)) as usize;
                    Value::Word(shared.get(place).copied().unwrap_or(0))
                }
                ValueKind::Buffer { .. } => Value::None,
                other => panic!("{other:?}"),
            });
        }
        for (thread, found) in row.into_iter().enumerate() {
            values[thread][index] = found;
        }
    }
}
