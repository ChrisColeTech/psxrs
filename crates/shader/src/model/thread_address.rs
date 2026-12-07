//! An address as a sum of a thread's numbers, each times a factor the dispatch knows. That
//! shows how far it can go, and whether two threads can have the same one. Any other address
//! is unknown here, and an access that needs it is refused.

mod floor;

use super::draw_values::DrawValues;
use super::{BinaryOp, Error, Input, Program, ValueId, ValueKind};

/// A thread's x, y and z numbers in its group, then its group's numbers in the dispatch.
pub(super) const AXES: usize = 6;

/// `base` plus each number times its factor, in the 32 bits registers have.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct ThreadAddress {
    pub base: u32,
    pub factors: [u32; AXES],
}

impl ThreadAddress {
    fn combine(self, other: Self, op: fn(u32, u32) -> u32) -> Self {
        let mut factors = self.factors;
        for (factor, other) in factors.iter_mut().zip(other.factors) {
            *factor = op(*factor, other);
        }
        Self {
            base: op(self.base, other.base),
            factors,
        }
    }

    fn scaled(self, by: u32) -> Self {
        Self {
            base: self.base.wrapping_mul(by),
            factors: self.factors.map(|factor| factor.wrapping_mul(by)),
        }
    }

    /// The sum divided by a power of two, when that is exact for every thread: nothing wraps,
    /// and it divides the base and every factor that counts.
    fn divided(self, by: u32, largest: [u32; AXES]) -> Option<Self> {
        self.last(largest)?;
        let mut result = self;
        for (factor, number) in result.factors.iter_mut().zip(largest) {
            if number == 0 {
                *factor = 0;
            }
        }
        let parts = result.factors.iter().chain([&result.base]);
        if !parts.into_iter().all(|part| part.is_multiple_of(by)) {
            return None;
        }
        result.base /= by;
        result.factors = result.factors.map(|factor| factor / by);
        Some(result)
    }

    fn is_constant(self) -> bool {
        self.factors == [0; AXES]
    }

    /// The largest address, when no thread's wraps past 32 bits. `largest` is the largest
    /// value of each number.
    pub fn last(self, largest: [u32; AXES]) -> Option<u32> {
        let mut last = u64::from(self.base);
        for (factor, number) in self.factors.into_iter().zip(largest) {
            last = last.checked_add(u64::from(factor) * u64::from(number))?;
        }
        u32::try_from(last).ok()
    }

    /// Whether every thread's address is a whole dword.
    pub fn whole_dwords(self, largest: [u32; AXES]) -> bool {
        let moving = self.factors.into_iter().zip(largest);
        let mut steps = moving.filter(|(_, number)| *number > 0);
        self.base.is_multiple_of(4) && steps.all(|(factor, _)| factor.is_multiple_of(4))
    }

    /// Whether `bytes` bytes at each thread's address are apart from every other thread's.
    /// From the smallest factor up, each one must step over everything the numbers before it
    /// reach. `counts` is how many values each number takes. One that takes a single value
    /// can't tell threads apart, and needs no factor. `last` must have shown that nothing
    /// wraps.
    pub fn apart(self, counts: [u32; AXES], bytes: u64) -> bool {
        let mut axes: Vec<(u64, u64)> = self
            .factors
            .into_iter()
            .zip(counts)
            .filter(|(_, count)| *count > 1)
            .map(|(factor, count)| (factor.into(), count.into()))
            .collect();
        axes.sort_unstable();
        let mut reached = bytes;
        for (factor, count) in axes {
            if factor < reached {
                return false;
            }
            match factor
                .checked_mul(count - 1)
                .and_then(|step| step.checked_add(reached))
            {
                Some(next) => reached = next,
                None => return false,
            }
        }
        true
    }
}

fn axis(input: Input) -> Option<usize> {
    match input {
        Input::ThreadId(component) if component < 3 => Some(component.into()),
        Input::GroupId(component) if component < 3 => Some(3 + usize::from(component)),
        _ => None,
    }
}

/// Every value of a program that is such a sum in one dispatch.
pub(super) struct ThreadAddresses {
    known: Vec<Option<ThreadAddress>>,
    /// A sum shifted right by a constant that isn't exact for every thread: the sum and the
    /// shift. Threads can share its value (`dispatch_texels.rs` takes it for a texel store's
    /// coordinate); no other use reads it.
    floors: Vec<Option<(ThreadAddress, u32)>>,
    largest: [u32; AXES],
}

impl ThreadAddresses {
    /// `needed` marks the values that are worked out. Each one's operands must be marked too.
    /// `largest` is the largest value of each number.
    pub fn new(
        program: &Program,
        needed: &[bool],
        values: &mut DrawValues<'_>,
        largest: [u32; AXES],
    ) -> Result<Self, Error> {
        let known = vec![None; program.values.len()];
        let floors = vec![None; program.values.len()];
        let mut known = Self {
            known,
            floors,
            largest,
        };
        for (index, value) in program.values.iter().enumerate() {
            if !needed.get(index).copied().unwrap_or(false) {
                continue;
            }
            let id = ValueId(index as u32);
            values.add(id)?;
            known.known[index] = match values.word(id) {
                Some(base) => Some(ThreadAddress {
                    base,
                    ..ThreadAddress::default()
                }),
                None => known.sum(&value.kind),
            };
            if known.known[index].is_none() {
                known.floors[index] = known.floor(&value.kind);
            }
        }
        Ok(known)
    }

    pub fn get(&self, id: ValueId) -> Option<ThreadAddress> {
        self.known.get(id.0 as usize).copied().flatten()
    }

    /// Additions, subtractions and products with a constant hold for any 32-bit words, so
    /// they need nothing shown about wrapping. A shift to the right does (`divided`).
    fn sum(&self, kind: &ValueKind) -> Option<ThreadAddress> {
        match kind {
            ValueKind::Input(input) => {
                let mut address = ThreadAddress::default();
                address.factors[axis(*input)?] = 1;
                Some(address)
            }
            ValueKind::Binary { op, left, right } => {
                let (left, right) = (self.get(*left)?, self.get(*right)?);
                match op {
                    BinaryOp::Add => Some(left.combine(right, u32::wrapping_add)),
                    BinaryOp::Subtract => Some(left.combine(right, u32::wrapping_sub)),
                    BinaryOp::Multiply if right.is_constant() => Some(left.scaled(right.base)),
                    BinaryOp::Multiply if left.is_constant() => Some(right.scaled(left.base)),
                    // As in the module, only the low five bits of a shift's count are used.
                    BinaryOp::ShiftLeft if right.is_constant() => {
                        Some(left.scaled(1_u32.wrapping_shl(right.base)))
                    }
                    BinaryOp::ShiftRightLogical if right.is_constant() => {
                        left.divided(1_u32.wrapping_shl(right.base), self.largest)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
