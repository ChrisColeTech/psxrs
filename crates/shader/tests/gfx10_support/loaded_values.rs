//! A module's values for one compute thread, from its IR, with its user data, the words of
//! its one bound buffer (`table`, read by `BufferWord`) and guest memory (`memory`, read by
//! `GuestBufferWord`). For checking loads through a V# loaded at run time against their
//! definitions (`loaded_program.rs`).

use std::collections::HashMap;

use shader::{Input, Operation, Program, ValueId, ValueKind};

use super::loaded_program::WAVE;

pub struct Thread<'a> {
    pub program: &'a Program,
    pub thread: u32,
    pub user: &'a [u32],
    pub table: &'a [u32],
    pub memory: &'a dyn Fn(u64) -> u32,
    /// Whether a `GuestBufferWord` the thread evaluated has no rule (`unruled`).
    pub unruled: bool,
    done: HashMap<ValueId, u32>,
}

impl<'a> Thread<'a> {
    pub fn new(
        program: &'a Program,
        thread: u32,
        (user, table): (&'a [u32], &'a [u32]),
        memory: &'a dyn Fn(u64) -> u32,
    ) -> Self {
        Self {
            program,
            thread,
            user,
            table,
            memory,
            unruled: false,
            done: HashMap::new(),
        }
    }

    /// The values the thread stores, in program order.
    pub fn stored(&mut self) -> Vec<u32> {
        let values: Vec<_> = (self.program.block.iter())
            .filter_map(|operation| match operation {
                Operation::StoreDword { value, .. } => Some(*value),
                _ => None,
            })
            .collect();
        values.into_iter().map(|value| self.at(value)).collect()
    }

    pub fn at(&mut self, id: ValueId) -> u32 {
        if let Some(found) = self.done.get(&id) {
            return *found;
        }
        let kind = self.program.values[id.0 as usize].kind.clone();
        let value = match &kind {
            ValueKind::Constant(value) => *value,
            ValueKind::Flag(value) => u32::from(*value),
            ValueKind::Input(Input::ThreadId(0)) => self.thread,
            ValueKind::Input(_) | ValueKind::Buffer { .. } => 0,
            ValueKind::UserData(register) => self.user[usize::from(*register)],
            ValueKind::BufferWord { dword, .. } => {
                let dword = self.at(*dword) as usize;
                self.table.get(dword).copied().unwrap_or(0)
            }
            ValueKind::GuestBufferWord {
                address: [low, high],
                inside,
                unruled,
            } => {
                self.unruled |= self.at(*unruled) != 0;
                match self.at(*inside) {
                    0 => 0,
                    _ => (self.memory)(u64::from(self.at(*high)) << 32 | u64::from(self.at(*low))),
                }
            }
            // The value lane `lane` of the thread's wave of `WAVE` has.
            ValueKind::Shuffle { value, lane } => {
                let thread = self.thread & !(WAVE - 1) | self.at(*lane) & (WAVE - 1);
                let (user, table) = (self.user, self.table);
                Thread::new(self.program, thread, (user, table), self.memory).at(*value)
            }
            // The first lane of the wave where `on` holds.
            ValueKind::FirstOn(on) => (0..WAVE)
                .find(|lane| {
                    let thread = self.thread & !(WAVE - 1) | lane;
                    let (user, table) = (self.user, self.table);
                    Thread::new(self.program, thread, (user, table), self.memory).at(*on) != 0
                })
                .expect("a lane on"),
            ValueKind::Unary { op, value } => op.evaluate(self.at(*value)).expect("exact"),
            ValueKind::Ternary { op, operands } => {
                let operands = operands.map(|operand| self.at(operand));
                op.evaluate(operands).expect("exact")
            }
            ValueKind::Binary { op, left, right } => {
                let (left, right) = (self.at(*left), self.at(*right));
                op.evaluate(left, right).expect("exact")
            }
            ValueKind::Compare {
                domain,
                mask,
                left,
                right,
            } => u32::from(domain.compare(*mask, self.at(*left), self.at(*right))),
            ValueKind::Logic { op, left, right } => {
                let (left, right) = (self.at(*left) != 0, self.at(*right) != 0);
                u32::from(op.evaluate(left, right))
            }
            ValueKind::LogicNot { value } => u32::from(self.at(*value) == 0),
            ValueKind::Select {
                condition,
                if_true,
                if_false,
            } => match self.at(*condition) {
                0 => self.at(*if_false),
                _ => self.at(*if_true),
            },
            other => panic!("{other:?}"),
        };
        self.done.insert(id, value);
        value
    }
}
