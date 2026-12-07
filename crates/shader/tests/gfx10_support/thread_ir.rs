//! Evaluates a compute module's IR for one thread, loops included, and gives the dwords of
//! shared memory it touches, whichever way: what `translate/thread_private.rs` proves about
//! every thread at once, found here thread by thread.

use shader::{Input, Operation, Program, UnaryOp, ValueId, ValueKind};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    None,
    Word(u32),
    Bit(bool),
}

struct Thread<'a> {
    program: &'a Program,
    thread: u32,
    user: &'a [u32],
    values: Vec<Value>,
    touched: Vec<u32>,
    /// What shared memory holds at a dword, when the evaluation reads it.
    memory: &'a dyn Fn(u32) -> u32,
    /// The dword stores, by byte offset.
    stored: Vec<(u32, u32)>,
}

impl Thread<'_> {
    fn word(&self, id: ValueId) -> u32 {
        match self.values[id.0 as usize] {
            Value::Word(word) => word,
            other => panic!("value {} is {other:?}", id.0),
        }
    }

    fn bit(&self, id: ValueId) -> bool {
        match self.values[id.0 as usize] {
            Value::Bit(bit) => bit,
            other => panic!("value {} is {other:?}", id.0),
        }
    }

    fn evaluate(&mut self, kind: &ValueKind) -> Value {
        match kind {
            ValueKind::Constant(word) => Value::Word(*word),
            ValueKind::Flag(bit) => Value::Bit(*bit),
            ValueKind::Input(Input::ThreadId(0)) => Value::Word(self.thread),
            ValueKind::Input(Input::ThreadId(_) | Input::GroupId(_)) => Value::Word(0),
            ValueKind::UserData(register) => Value::Word(self.user[usize::from(*register)]),
            ValueKind::Binary { op, left, right } => {
                let (left, right) = (self.word(*left), self.word(*right));
                Value::Word(op.evaluate(left, right).expect("an exact operation"))
            }
            ValueKind::Compare {
                domain,
                mask,
                left,
                right,
            } => Value::Bit(domain.compare(*mask, self.word(*left), self.word(*right))),
            ValueKind::Logic { op, left, right } => {
                Value::Bit(op.evaluate(self.bit(*left), self.bit(*right)))
            }
            ValueKind::LogicNot { value } => Value::Bit(!self.bit(*value)),
            ValueKind::Select {
                condition,
                if_true,
                if_false,
            } => {
                let chosen = if self.bit(*condition) {
                    if_true
                } else {
                    if_false
                };
                self.values[chosen.0 as usize]
            }
            ValueKind::SharedWord { dword } => {
                self.touched.push(self.word(*dword));
                Value::Word((self.memory)(self.word(*dword)))
            }
            ValueKind::Unary { op, value } => {
                let word = self.word(*value);
                Value::Word(match (op.evaluate(word), op) {
                    (Some(done), _) => done,
                    (None, UnaryOp::Reciprocal) => (1.0 / f32::from_bits(word)).to_bits(),
                    (None, other) => panic!("{other:?} is not evaluated"),
                })
            }
            ValueKind::Buffer { .. } => Value::None,
            other => panic!("{other:?} is not evaluated"),
        }
    }

    /// The shared accesses in the effects `range`, under their guards.
    fn effects(&mut self, range: std::ops::Range<usize>) {
        for operation in &self.program.block[range] {
            match operation {
                Operation::Shared { dword, guard, .. }
                    if guard.is_none_or(|guard| self.bit(guard)) =>
                {
                    self.touched.push(self.word(*dword));
                }
                Operation::StoreDword {
                    byte_offset,
                    value,
                    guard,
                    update: None,
                    ..
                } if guard.is_none_or(|guard| self.bit(guard)) => {
                    let store = (self.word(*byte_offset), self.word(*value));
                    self.stored.push(store);
                }
                _ => {}
            }
        }
    }

    /// The values in a range, and each loop that starts in it, with its effects each turn.
    fn run(&mut self, start: u32, end: u32, inside: Option<usize>) {
        let program = self.program;
        let mut next = start;
        while next < end {
            let starts = |index: &usize| program.loops[*index].values.start == next;
            let outer = (0..program.loops.len())
                .filter(|index| Some(*index) != inside && starts(index))
                .max_by_key(|index| program.loops[*index].values.end);
            let Some(index) = outer else {
                let kind = &program.values[next as usize].kind;
                if *kind != ValueKind::Carried {
                    self.values[next as usize] = self.evaluate(kind);
                }
                next += 1;
                continue;
            };
            let body = &program.loops[index];
            let slot = |id: ValueId| id.0 as usize;
            for carry in &body.carried {
                self.values[slot(carry.variable)] = self.values[slot(carry.initial)];
            }
            loop {
                self.run(body.values.start, body.values.end, Some(index));
                self.effects(body.effects.start as usize..body.effects.end as usize);
                if !self.bit(body.again) {
                    break;
                }
                let held: Vec<Value> = body
                    .carried
                    .iter()
                    .map(|carry| self.values[slot(carry.next)])
                    .collect();
                for (carry, value) in body.carried.iter().zip(held) {
                    self.values[slot(carry.variable)] = value;
                }
            }
            next = body.values.end;
        }
    }
}

/// The dwords of shared memory thread `thread` of the group touches, in the order it does
/// (the loops' accesses once a turn, then those outside every loop).
pub fn touched(program: &Program, thread: u32, user: &[u32]) -> Vec<u32> {
    evaluate(program, thread, user, &|_| 0).touched
}

/// The dword stores (byte offset, word) of thread `thread` where shared memory holds
/// `memory(dword)`, which the program's earlier stretches are taken to have left there.
pub fn stores(
    program: &Program,
    thread: u32,
    user: &[u32],
    memory: &dyn Fn(u32) -> u32,
) -> Vec<(u32, u32)> {
    evaluate(program, thread, user, memory).stored
}

fn evaluate<'a>(
    program: &'a Program,
    thread: u32,
    user: &'a [u32],
    memory: &'a dyn Fn(u32) -> u32,
) -> Thread<'a> {
    let mut evaluation = Thread {
        program,
        thread,
        user,
        values: vec![Value::None; program.values.len()],
        touched: Vec::new(),
        memory,
        stored: Vec::new(),
    };
    evaluation.run(0, program.values.len() as u32, None);
    let outside = |index: &usize| {
        !program
            .loops
            .iter()
            .any(|body| body.effects.contains(&(*index as u32)))
    };
    for index in (0..program.block.len()).filter(outside) {
        evaluation.effects(index..index + 1);
    }
    evaluation
}
