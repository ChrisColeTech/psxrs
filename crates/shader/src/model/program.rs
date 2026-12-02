use super::{Error, FormattedLoad, ValueId, ValueKind, ValueType};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Value {
    pub ty: ValueType,
    pub kind: ValueKind,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ExportTarget {
    RenderTarget(u8),
    /// The pixel's depth, in channel x.
    Depth,
    Position(u8),
    /// The layer of the target to draw to, an integer in channel x.
    Layer,
    Parameter(u8),
}

/// An effect. A `guard` is the lane's predicate at that point of the program: the effect
/// happens only when it is true. `None` means always.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Operation {
    StoreDword {
        resource: ValueId,
        byte_offset: ValueId,
        value: ValueId,
        guard: Option<ValueId>,
    },
    /// Replaces the bits of `mask` in dword `dword` of a buffer with `value`'s, and leaves the
    /// others to whichever thread stores them. With no bit set, the dword isn't accessed.
    StoreBits {
        resource: ValueId,
        dword: ValueId,
        value: ValueId,
        mask: ValueId,
        guard: Option<ValueId>,
    },
    /// Channels the instruction's enable mask leaves out are `None`.
    Export {
        target: ExportTarget,
        values: [Option<ValueId>; 4],
        guard: Option<ValueId>,
    },
    /// A pixel whose lane is off at an export that carries the valid mask is not written.
    Discard {
        unless: ValueId,
    },
    End,
}

impl Operation {
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Self::StoreDword {
                resource,
                byte_offset,
                value,
                guard,
            } => [Some(*resource), Some(*byte_offset), Some(*value), *guard]
                .into_iter()
                .flatten()
                .collect(),
            Self::StoreBits {
                resource,
                dword,
                value,
                mask,
                guard,
            } => [*resource, *dword, *value, *mask]
                .into_iter()
                .chain(*guard)
                .collect(),
            Self::Export { values, guard, .. } => {
                values.iter().chain([guard]).flatten().copied().collect()
            }
            Self::Discard { unless } => vec![*unless],
            Self::End => Vec::new(),
        }
    }
}

/// A loop variable: `variable` (a `ValueKind::Carried`) holds `initial` in the first
/// iteration and the previous iteration's `next` in every later one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Carry {
    pub variable: ValueId,
    pub initial: ValueId,
    pub next: ValueId,
}

/// A loop whose body always runs once and runs again while `again` holds. The body is the
/// values and the effects in the two ranges; what it computes in its last iteration stays
/// readable after the loop.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Loop {
    pub values: std::ops::Range<u32>,
    pub effects: std::ops::Range<u32>,
    pub again: ValueId,
    pub carried: Vec<Carry>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Program {
    pub values: Vec<Value>,
    pub block: Vec<Operation>,
    /// The loops, each a range of `values` and of `block`; they nest or are disjoint.
    pub loops: Vec<Loop>,
    /// The formatted loads, in program order.
    pub formatted: Vec<FormattedLoad>,
}

impl Program {
    pub(crate) fn add_value(&mut self, ty: ValueType, kind: ValueKind) -> Result<ValueId, Error> {
        let index = u32::try_from(self.values.len())
            .map_err(|_| Error::InvalidIr("value arena exceeds u32 indices".into()))?;
        self.values.push(Value { ty, kind });
        Ok(ValueId(index))
    }

    pub fn value(&self, id: ValueId) -> Result<&Value, Error> {
        self.values
            .get(id.0 as usize)
            .ok_or_else(|| Error::InvalidIr(format!("value {} is outside the arena", id.0)))
    }
}
