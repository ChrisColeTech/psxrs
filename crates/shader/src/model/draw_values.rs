//! IR values that are the same for a whole draw, worked out from its user data and memory.

#[path = "draw_buffer_word.rs"]
mod buffer_word;

use super::fetched_buffer::IndexSource;
use super::{BinaryOp, Error, Generation, Program, ValueId, ValueKind, WordPath};
use crate::constants::{DWORD_ADDRESS_MASK, DWORD_BYTES};

/// Reads one dword of the draw's memory, or `None` when nothing is mapped there.
pub type ReadDword<'a> = &'a mut dyn FnMut(u64) -> Option<u32>;

const STEP: u64 = DWORD_BYTES as u64;

/// A value the draw can know. Anything that only a lane knows stays unknown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Known {
    Word(u32),
    Bit(bool),
}

pub(super) struct DrawValues<'a> {
    program: &'a Program,
    user_data: &'a [u32],
    read: ReadDword<'a>,
    /// The bits of a high word that are part of an address (`Generation::address_high_mask`).
    high_mask: u32,
    known: Vec<Option<Known>>,
}

/// A pointer and a byte offset as an address. Scalar loads ignore the low two bits of each
/// part. Only `high_mask`'s bits of the high word are the base: the rest is other fields.
fn address(high_mask: u32, [low, high]: [u32; 2], bytes: u64) -> u64 {
    let base = u64::from(high & high_mask) << u32::BITS | u64::from(low);
    (base & DWORD_ADDRESS_MASK).wrapping_add(bytes)
}

impl<'a> DrawValues<'a> {
    pub fn new(
        program: &'a Program,
        user_data: &'a [u32],
        read: ReadDword<'a>,
        generation: Generation,
    ) -> Self {
        Self {
            program,
            user_data,
            read,
            high_mask: generation.address_high_mask(),
            known: vec![None; program.values.len()],
        }
    }

    /// Works out one value. Those it needs come first.
    pub fn add(&mut self, id: ValueId) -> Result<(), Error> {
        let program = self.program;
        let known = self.evaluate(&program.value(id)?.kind)?;
        self.known[id.0 as usize] = known;
        Ok(())
    }

    fn get(&self, id: ValueId) -> Option<Known> {
        self.known.get(id.0 as usize).copied().flatten()
    }

    pub fn word(&self, id: ValueId) -> Option<u32> {
        match self.get(id) {
            Some(Known::Word(word)) => Some(word),
            _ => None,
        }
    }

    fn bit(&self, id: ValueId) -> Option<bool> {
        match self.get(id) {
            Some(Known::Bit(bit)) => Some(bit),
            _ => None,
        }
    }

    pub(super) fn dword(&mut self, address: u64) -> Result<u32, Error> {
        (self.read)(address).ok_or(Error::UnmappedAddress(address))
    }

    fn user(&self, register: u8) -> Result<u32, Error> {
        let missing = Error::MissingUserSgpr {
            base: register,
            available: self.user_data.len(),
        };
        let word = self.user_data.get(usize::from(register));
        word.copied().ok_or(missing)
    }

    /// The word at `path`.
    pub fn at(&mut self, path: &WordPath) -> Result<u32, Error> {
        let Some((last, pointers)) = path.hops.split_last() else {
            return self.user(path.register);
        };
        let next = path.register.saturating_add(1);
        let mut words = [self.user(path.register)?, self.user(next)?];
        for hop in pointers {
            let first = address(self.high_mask, words, u64::from(*hop) * STEP);
            words = [self.dword(first)?, self.dword(first.wrapping_add(STEP))?];
        }
        self.dword(address(self.high_mask, words, u64::from(*last) * STEP))
    }

    fn evaluate(&mut self, kind: &ValueKind) -> Result<Option<Known>, Error> {
        let word = |value: Option<u32>| value.map(Known::Word);
        let bit = |value: Option<bool>| value.map(Known::Bit);
        Ok(match kind {
            ValueKind::Constant(value) => Some(Known::Word(*value)),
            ValueKind::Flag(value) => Some(Known::Bit(*value)),
            ValueKind::UserData(register) => Some(Known::Word(self.user(*register)?)),
            ValueKind::TableWord(path) => Some(Known::Word(self.at(path)?)),
            ValueKind::PointerWord {
                pointer,
                bytes,
                dword,
            } => {
                let Some(bytes) = self.word(*bytes) else {
                    return Ok(None);
                };
                let high = pointer.offset(1);
                let high = high.ok_or_else(|| Error::InvalidIr("a pointer's path".into()))?;
                let words = [self.at(pointer)?, self.at(&high)?];
                let bytes = u64::from(bytes) & DWORD_ADDRESS_MASK;
                let first = address(self.high_mask, words, bytes + u64::from(*dword) * STEP);
                Some(Known::Word(self.dword(first)?))
            }
            ValueKind::BufferWord { buffer, dword } => match self.word(*dword) {
                Some(dword) => Some(Known::Word(self.buffer_word(*buffer, dword)?)),
                None => None,
            },
            ValueKind::Unary { op, value } => word(self.word(*value).and_then(|v| op.evaluate(v))),
            ValueKind::Binary { op, left, right } => {
                let sources = self.word(*left).zip(self.word(*right));
                word(sources.and_then(|(left, right)| op.evaluate(left, right)))
            }
            ValueKind::Compare {
                domain,
                mask,
                left,
                right,
            } => {
                let sources = self.word(*left).zip(self.word(*right));
                bit(sources.map(|(left, right)| domain.compare(*mask, left, right)))
            }
            ValueKind::Logic { op, left, right } => {
                let sources = self.bit(*left).zip(self.bit(*right));
                bit(sources.map(|(left, right)| op.evaluate(left, right)))
            }
            ValueKind::LogicNot { value } => bit(self.bit(*value).map(|value| !value)),
            ValueKind::Select {
                condition,
                if_true,
                if_false,
            } => match self.bit(*condition) {
                Some(true) => self.get(*if_true),
                Some(false) => self.get(*if_false),
                None => None,
            },
            _ => None,
        })
    }

    /// The index as an input plus something the draw knows, when that is all it is.
    pub fn index(&self, mut id: ValueId) -> Option<IndexSource> {
        let mut base = 0_u32;
        loop {
            id = match &self.program.values.get(id.0 as usize)?.kind {
                ValueKind::Input(input) => {
                    let input = *input;
                    return Some(IndexSource { input, base });
                }
                ValueKind::Select {
                    condition,
                    if_true,
                    if_false,
                } => match self.bit(*condition)? {
                    true => *if_true,
                    false => *if_false,
                },
                ValueKind::Binary {
                    op: BinaryOp::Add,
                    left,
                    right,
                } => {
                    let (known, rest) = match (self.word(*left), self.word(*right)) {
                        (Some(known), None) => (known, right),
                        (None, Some(known)) => (known, left),
                        _ => return None,
                    };
                    base = base.wrapping_add(known);
                    *rest
                }
                _ => return None,
            }
        }
    }
}
