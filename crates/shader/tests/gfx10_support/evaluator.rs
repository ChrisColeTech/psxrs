//! Evaluates a translated program's IR for one lane, loops included, in the same world as the
//! interpreter.

use std::collections::BTreeMap;

use shader::{ExportTarget, Operation, Program, UnaryOp, ValueId, ValueKind, WordPath};

use super::interpreter;
use super::world::World;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    None,
    Word(u32),
    Bit(bool),
    Vector([f32; 4]),
}

pub struct Evaluation {
    pub exports: Vec<(ExportTarget, [Option<u32>; 4])>,
    pub discarded: bool,
    /// The bytes stored, by address.
    pub writes: BTreeMap<u64, u8>,
}

impl Evaluation {
    /// Stores the masked bytes of a dword of access `load`'s binding. A byte is stored whole
    /// or not at all, and a dword with no byte stored can be outside the binding.
    fn store(&mut self, world: &World, load: u32, [dword, value, mask]: [u32; 3]) {
        if mask == 0 {
            return;
        }
        let start = world.bound_address(load, dword);
        let bytes = value.to_le_bytes().into_iter().zip(mask.to_le_bytes());
        for (address, (value, mask)) in (start..).zip(bytes) {
            assert!(mask == 0 || mask == 0xff, "a part of a byte: {mask:x}");
            if mask != 0 {
                self.writes.insert(address, value);
            }
        }
    }
}

/// An operation's result. The interpreter gives those that are not exactly defined.
fn unary(op: UnaryOp, word: u32) -> u32 {
    let named = match op {
        UnaryOp::Reciprocal => "v_rcp_f32",
        UnaryOp::ReciprocalSqrt => "v_rsq_f32",
        UnaryOp::Sqrt => "v_sqrt_f32",
        UnaryOp::Exp2 => "v_exp_f32",
        UnaryOp::Log2 => "v_log_f32",
        UnaryOp::SinTurns => "v_sin_f32",
        UnaryOp::CosTurns => "v_cos_f32",
        _ => return op.evaluate(word).expect("an exact operation"),
    };
    let value = interpreter::unary(named, f32::from_bits(word));
    value.expect("an inexact operation").to_bits()
}

struct Evaluator<'a> {
    program: &'a Program,
    world: &'a World,
    values: Vec<Value>,
}

impl Evaluator<'_> {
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

    /// The first two words of the descriptor a resource value names.
    fn descriptor(&self, id: ValueId) -> (u32, u32) {
        match &self.program.values[id.0 as usize].kind {
            ValueKind::Buffer { descriptor }
            | ValueKind::Image { descriptor, .. }
            | ValueKind::Sampler { descriptor } => {
                (self.world.at(descriptor, 0), self.world.at(descriptor, 1))
            }
            other => panic!("{other:?}"),
        }
    }

    fn evaluate(&self, kind: &ValueKind) -> Value {
        let words = |ids: &[ValueId]| -> Vec<u32> { ids.iter().map(|id| self.word(*id)).collect() };
        Value::Word(match kind {
            ValueKind::Constant(word) => *word,
            ValueKind::Flag(bit) => return Value::Bit(*bit),
            ValueKind::Input(input) => self.world.input(*input),
            ValueKind::UserData(register) => self.world.at(&WordPath::user_data(*register), 0),
            ValueKind::TableWord(path) => self.world.at(path, 0),
            ValueKind::Unary { op, value } => unary(*op, self.word(*value)),
            ValueKind::Binary { op, left, right } => {
                let (left, right) = (self.word(*left), self.word(*right));
                op.evaluate(left, right).expect("an exact operation")
            }
            ValueKind::Ternary { op, operands } => op
                .evaluate(operands.map(|id| self.word(id)))
                .expect("an exact operation"),
            ValueKind::Compare {
                domain,
                mask,
                left,
                right,
            } => return Value::Bit(domain.compare(*mask, self.word(*left), self.word(*right))),
            ValueKind::Logic { op, left, right } => {
                return Value::Bit(op.evaluate(self.bit(*left), self.bit(*right)));
            }
            ValueKind::LogicNot { value } => return Value::Bit(!self.bit(*value)),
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
                return self.values[chosen.0 as usize];
            }
            ValueKind::Attribute { index, channel, .. } => {
                let [origin, along, across] = self.world.plane(*index, *channel);
                let [first, second] = self.world.weights;
                (second * across + (first * along + origin)).to_bits()
            }
            ValueKind::Sample {
                image,
                sampler,
                coordinates,
                ..
            } => {
                let (image, sampler) = (self.descriptor(*image).0, self.descriptor(*sampler).0);
                let coordinates = words(coordinates);
                return Value::Vector(self.world.texel(image, Some(sampler), &coordinates));
            }
            ValueKind::Texel {
                image, coordinates, ..
            } => {
                let image = self.descriptor(*image).0;
                return Value::Vector(self.world.texel(image, None, &words(coordinates)));
            }
            ValueKind::Extract { vector, component } => match self.values[vector.0 as usize] {
                Value::Vector(vector) => vector[usize::from(*component)].to_bits(),
                other => panic!("{other:?}"),
            },
            ValueKind::PointerWord {
                pointer,
                bytes,
                dword,
            } => self.world.behind(pointer, self.word(*bytes), *dword),
            ValueKind::FetchedWord { load, word } => {
                let fetched = &self.world.fetched[*load as usize];
                let words = fetched.buffer.words(fetched.before).expect("its words");
                words[*word as usize]
            }
            ValueKind::BufferWord { buffer, dword }
                if let ValueKind::FetchedBuffer { load } =
                    self.program.values[buffer.0 as usize].kind =>
            {
                self.world.bound(load, self.word(*dword))
            }
            ValueKind::BufferWord { buffer, dword } => {
                let (low, high) = self.descriptor(*buffer);
                let base = u64::from(high & 0xffff) << 32 | u64::from(low);
                let address = base + 4 * u64::from(self.word(*dword));
                self.world.memory(address)
            }
            ValueKind::InterpolationSetup { .. }
            | ValueKind::FetchedBuffer { .. }
            | ValueKind::Buffer { .. }
            | ValueKind::Image { .. }
            | ValueKind::Sampler { .. } => return Value::None,
            other => panic!("{other:?} is not evaluated"),
        })
    }

    /// Evaluates the values in a range, and each loop that starts after its first one until
    /// it ends.
    fn run(&mut self, start: u32, end: u32, inside: Option<usize>) {
        let program = self.program;
        let mut next = start;
        while next < end {
            let starts = |index: &usize| program.loops[*index].values.start == next;
            let outer = (0..program.loops.len())
                .filter(|index| Some(*index) != inside && starts(index))
                .filter(|index| program.loops[*index].values.end <= end)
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
                if !self.bit(body.again) {
                    break;
                }
                let held = body
                    .carried
                    .iter()
                    .map(|carry| self.values[slot(carry.next)]);
                let held: Vec<Value> = held.collect();
                for (carry, value) in body.carried.iter().zip(held) {
                    self.values[slot(carry.variable)] = value;
                }
            }
            next = body.values.end;
        }
    }
}

pub fn run(program: &Program, world: &World) -> Evaluation {
    let mut evaluator = Evaluator {
        program,
        world,
        values: vec![Value::None; program.values.len()],
    };
    evaluator.run(0, program.values.len() as u32, None);
    let mut evaluation = Evaluation {
        exports: Vec::new(),
        discarded: false,
        writes: BTreeMap::new(),
    };
    assert!(program.loops.iter().all(|body| body.effects.is_empty()));
    for operation in &program.block {
        match operation {
            Operation::Discard { unless } => evaluation.discarded |= !evaluator.bit(*unless),
            Operation::Export {
                target,
                values,
                guard,
            } if guard.is_none_or(|guard| evaluator.bit(guard)) => {
                let words = values.map(|value| value.map(|id| evaluator.word(id)));
                evaluation.exports.push((*target, words));
            }
            Operation::Export { .. } | Operation::End => {}
            Operation::StoreBits {
                resource,
                dword,
                value,
                mask,
                guard,
            } => {
                if guard.is_none_or(|guard| evaluator.bit(guard)) {
                    let [dword, value, mask] = [dword, value, mask].map(|id| evaluator.word(*id));
                    let ValueKind::FetchedBuffer { load } =
                        program.values[resource.0 as usize].kind
                    else {
                        panic!("{operation:?}");
                    };
                    evaluation.store(world, load, [dword, value, mask]);
                }
            }
            Operation::StoreDword { .. } => panic!("{operation:?}"),
        }
    }
    evaluation
}
