use super::{Error, FormattedLoad, SharedOp, ValueId, ValueKind, ValueType, WordPath};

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
    /// `image_store`: four float channels to the texel at the integer coordinates. A texel
    /// outside the image is not written (the console drops it).
    StoreTexel {
        image: ValueId,
        coordinates: Vec<ValueId>,
        values: [ValueId; 4],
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
    /// One dword of the group's shared memory (LDS); past its end nothing happens. An update
    /// returns the word it found in `result`, a `ValueKind::SharedResult`, when one is read.
    Shared {
        op: SharedOp,
        dword: ValueId,
        value: ValueId,
        guard: Option<ValueId>,
        result: Option<ValueId>,
    },
    /// Every thread of the group gets here before any goes on, when `group`; otherwise only
    /// this thread's own shared-memory accesses are ordered. The values from `after` on are
    /// computed after it.
    Barrier {
        after: u32,
        group: bool,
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
            Self::StoreTexel {
                image,
                coordinates,
                values,
                guard,
            } => [*image]
                .into_iter()
                .chain(coordinates.iter().copied())
                .chain(values.iter().copied())
                .chain(*guard)
                .collect(),
            Self::Export { values, guard, .. } => {
                values.iter().chain([guard]).flatten().copied().collect()
            }
            Self::Discard { unless } => vec![*unless],
            Self::Shared {
                dword,
                value,
                guard,
                ..
            } => [Some(*dword), Some(*value), *guard]
                .into_iter()
                .flatten()
                .collect(),
            Self::Barrier { .. } | Self::End => Vec::new(),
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
    /// Where each gfx7 untyped load's V# is, in program order (`UntypedFormat`).
    pub untyped: Vec<WordPath>,
    /// A compute program's dword accesses with `idxen`, by the value that places them.
    pub records: Vec<RecordAccess>,
    /// What the module was compiled for: user-data word `index`, masked, is `value`. A
    /// formatted store's V# sets them; a dispatch whose words differ needs another module.
    pub requires: Vec<UserWord>,
}

/// One user-data word's bits a module depends on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UserWord {
    pub index: usize,
    pub mask: u32,
    pub value: u32,
}

impl UserWord {
    /// Whether a dispatch's user data has these bits.
    pub fn holds(&self, user_data: &[u32]) -> bool {
        user_data
            .get(self.index)
            .is_some_and(|word| word & self.mask == self.value)
    }
}

/// A dword a compute program loads or stores with `idxen`: `place` is the load's dword number
/// or the store's byte offset, which is `index` times the V#'s stride plus `inside`. A
/// dispatch's check needs the two apart, because the console's range check takes them apart.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecordAccess {
    pub place: ValueId,
    pub index: ValueId,
    /// The dword's first byte from the start of its record.
    pub inside: ValueId,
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
