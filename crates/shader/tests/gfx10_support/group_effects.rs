//! A compute module's IR for every thread of one group, effects and loops included, in the order
//! the device runs them (`backend/spirv/loops.rs`: the values before an effect that values must
//! follow, the effects up to it, then the rest; a loop turns for the whole group, which must
//! agree on its `again`). A thread whose guard is off does nothing: no store, no update, no
//! shared-memory write. Gives each thread's dword stores by byte offset, the sum each place got
//! from `Add` updates, and the shared memory at the end.

use std::collections::BTreeMap;
use std::ops::Range;

use shader::{Operation, Program, SharedOp, TexelAtomic, ValueKind};

use super::group_ir::{Value, bit, compute, word};

/// What a dword a test's device memory holds before anything is stored (`0xcc` bytes).
pub const POISON: u32 = 0xcccc_cccc;

pub struct Evaluated {
    pub stores: Vec<BTreeMap<u32, u32>>,
    /// Byte offset to the wrapping sum of the values added there.
    pub adds: BTreeMap<u32, u32>,
    /// Dword byte offset to the dword after the masked updates of sub-dword elements.
    pub words: BTreeMap<u32, u32>,
}

struct Group<'a> {
    program: &'a Program,
    shape: (usize, &'a [u32], usize),
    values: Vec<Vec<Value>>,
    shared: Vec<u32>,
    out: Evaluated,
}

/// Evaluates `program` for `threads` threads along x, in waves of `wave`, with `shared` dwords
/// of shared memory (zero at the start).
pub fn evaluate(
    program: &Program,
    (threads, user, wave): (usize, &[u32], usize),
    shared: usize,
) -> Evaluated {
    let mut group = Group {
        program,
        shape: (threads, user, wave),
        values: vec![vec![Value::None; program.values.len()]; threads],
        shared: vec![0; shared],
        out: Evaluated {
            stores: vec![BTreeMap::new(); threads],
            adds: BTreeMap::new(),
            words: BTreeMap::new(),
        },
    };
    group.region(0..program.values.len(), 0..program.block.len(), None);
    group.out
}

impl Group<'_> {
    fn values(&mut self, range: Range<usize>) {
        for index in range {
            compute(
                self.program,
                self.shape,
                &mut self.values,
                (index, &self.shared),
            );
        }
    }

    fn on(&self, thread: usize, guard: Option<shader::ValueId>) -> bool {
        guard.is_none_or(|guard| bit(self.values[thread][guard.0 as usize]))
    }

    fn effects(&mut self, range: Range<usize>) {
        let program = self.program;
        for operation in &program.block[range] {
            for thread in 0..self.shape.0 {
                let read = |id: shader::ValueId| word(self.values[thread][id.0 as usize]);
                match operation {
                    Operation::StoreDword {
                        byte_offset,
                        value,
                        guard,
                        update,
                        ..
                    } if self.on(thread, *guard) => {
                        let (place, value) = (read(*byte_offset), read(*value));
                        match update {
                            None => {
                                self.out.stores[thread].insert(place, value);
                            }
                            // A sub-dword element's masked update (`DwordUpdate::part`): its
                            // dword starts as the device's poison, in thread order.
                            Some(update) if update.part.is_some() => {
                                let word = self.out.words.entry(place & !3).or_insert(POISON);
                                match update.op {
                                    TexelAtomic::And => *word &= value,
                                    TexelAtomic::Or => *word |= value,
                                    other => panic!("{other:?} is not modelled for a part"),
                                }
                            }
                            Some(update) => {
                                assert_eq!(update.op, TexelAtomic::Add, "only adds are modelled");
                                assert!(update.result.is_none(), "no result is modelled");
                                let sum = self.out.adds.entry(place).or_insert(0);
                                *sum = sum.wrapping_add(value);
                            }
                        }
                    }
                    Operation::Shared {
                        op: SharedOp::Store,
                        dword,
                        value,
                        guard,
                        ..
                    } if self.on(thread, *guard) => {
                        let (dword, value) = (read(*dword) as usize, read(*value));
                        if let Some(slot) = self.shared.get_mut(dword) {
                            *slot = value;
                        }
                    }
                    Operation::Shared { op, guard, .. } if self.on(thread, *guard) => {
                        panic!("{op:?} is not modelled")
                    }
                    _ => {}
                }
            }
        }
    }

    /// The values and effects with no loop between them.
    fn stretch(&mut self, values: Range<usize>, effects: Range<usize>) {
        let (mut value, mut effect) = (values.start, effects.start);
        for index in effects.clone() {
            let program = self.program;
            let Operation::Barrier { after, .. } = program.block[index] else {
                continue;
            };
            let split = (after as usize).clamp(value, values.end);
            self.values(value..split);
            self.effects(effect..index + 1);
            (value, effect) = (split, index + 1);
        }
        self.values(value..values.end);
        self.effects(effect..effects.end);
    }

    fn region(&mut self, values: Range<usize>, effects: Range<usize>, inside: Option<usize>) {
        let program = self.program;
        let mut loops: Vec<usize> = (0..program.loops.len())
            .filter(|index| Some(*index) != inside)
            .filter(|index| {
                let inner = &program.loops[*index].values;
                values.start <= inner.start as usize && inner.end as usize <= values.end
            })
            .collect();
        loops.sort_by_key(|index| program.loops[*index].values.start);
        let (mut value, mut effect) = (values.start, effects.start);
        for index in loops {
            let body = &program.loops[index];
            let (inner, inner_effects) = (
                body.values.start as usize..body.values.end as usize,
                body.effects.start as usize..body.effects.end as usize,
            );
            // A loop inside the one just run.
            if inner.start < value {
                continue;
            }
            self.stretch(value..inner.start, effect..inner_effects.start);
            self.turn(index, inner.clone(), inner_effects.clone());
            (value, effect) = (inner.end, inner_effects.end);
        }
        self.stretch(value..values.end, effect..effects.end);
    }

    fn turn(&mut self, index: usize, values: Range<usize>, effects: Range<usize>) {
        let program = self.program;
        let body = &program.loops[index];
        for carry in &body.carried {
            for row in &mut self.values {
                row[carry.variable.0 as usize] = row[carry.initial.0 as usize];
            }
        }
        loop {
            self.region(values.clone(), effects.clone(), Some(index));
            let again: Vec<bool> = (self.values.iter())
                .map(|row| bit(row[body.again.0 as usize]))
                .collect();
            assert!(
                again.iter().all(|it| *it == again[0]),
                "the loop turns unevenly"
            );
            if !again[0] {
                break;
            }
            for row in &mut self.values {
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
    }
}

/// Whether the program's loops turn (a sanity check for tests).
pub fn has_group_vote(program: &Program) -> bool {
    program.loops.iter().any(|it| {
        matches!(
            program.values[it.again.0 as usize].kind,
            ValueKind::Subgroup(shader::SubgroupOp::AnyInGroup, _)
        )
    })
}
