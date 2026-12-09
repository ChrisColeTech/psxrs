pub use super::program_records::{
    BuiltFormat, ByteRead, DwordUpdate, RecordAccess, SlotStore, UserWord,
};
use super::{Error, FormattedLoad, SharedOp, TexelAtomic, ValueId, ValueKind, ValueType, WordPath};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Value {
    pub ty: ValueType,
    pub kind: ValueKind,
}

pub use super::export_target::ExportTarget;

/// An effect. A `guard` is the lane's predicate at that point of the program: the effect
/// happens only when it is true. `None` means always.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Operation {
    /// A dword store, or with `update` an atomic update of the dword.
    StoreDword {
        resource: ValueId,
        byte_offset: ValueId,
        value: ValueId,
        guard: Option<ValueId>,
        update: Option<DwordUpdate>,
    },
    /// `image_store`: four float channels to the texel at the integer coordinates. A texel
    /// outside the image is not written (the console drops it). `level` is the mip level
    /// `image_store_mip` names, from the T#'s base level.
    StoreTexel {
        image: ValueId,
        coordinates: Vec<ValueId>,
        level: Option<ValueId>,
        values: [ValueId; 4],
        guard: Option<ValueId>,
    },
    /// An image atomic: `op` combines the 32-bit texel at the integer coordinates with
    /// `value`. A texel outside the image is left alone. With `glc` the texel it found is
    /// `result` (a `ValueKind::UpdateResult`), 0 where it didn't run.
    AtomicTexel {
        image: ValueId,
        coordinates: Vec<ValueId>,
        op: TexelAtomic,
        value: ValueId,
        guard: Option<ValueId>,
        result: Option<ValueId>,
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
    /// returns the word it found in `result`, a `ValueKind::UpdateResult`, when one is read.
    /// With `gds` it is the Global Data Share instead: the console's own memory, kept on the
    /// device across dispatches (`translate/shared.rs`, `backend/spirv/gds.rs`).
    Shared {
        op: SharedOp,
        dword: ValueId,
        value: ValueId,
        guard: Option<ValueId>,
        result: Option<ValueId>,
        gds: bool,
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
                update,
            } => [Some(*resource), Some(*byte_offset), Some(*value), *guard]
                .into_iter()
                .chain(update.map(|update| Some(update.inside)))
                .chain(update.map(|update| update.op.compare()))
                .flatten()
                .collect(),
            Self::StoreTexel {
                image,
                coordinates,
                level,
                values,
                guard,
            } => [*image]
                .into_iter()
                .chain(coordinates.iter().copied())
                .chain(*level)
                .chain(values.iter().copied())
                .chain(*guard)
                .collect(),
            Self::AtomicTexel {
                image,
                coordinates,
                op,
                value,
                guard,
                ..
            } => [*image]
                .into_iter()
                .chain(coordinates.iter().copied())
                .chain([*value])
                .chain(op.compare())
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
            } => vec![*dword, *value].into_iter().chain(*guard).collect(),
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

/// A loop whose body runs once and again while `again` holds: the values and effects in the
/// two ranges. What its last iteration computes stays readable after the loop. The first of
/// `carried` is the lane's predicate at the header (`next` is `again`).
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
    /// A compute program's stores at slots counters gave, by the byte that places them.
    pub slots: Vec<SlotStore>,
    /// Dwords loaded for some of their bytes, by the value that numbers them.
    pub byte_reads: Vec<ByteRead>,
    /// The dword numbers of `s_buffer_load`s and the module's own-bounded ones (`bounded`).
    pub scalar: Vec<ValueId>,
    pub bounded: Vec<(ValueId, ValueId)>,
    /// What the module was compiled for: user-data word `index`, masked, is `value`. A
    /// formatted store's V# sets them; a dispatch whose words differ needs another module.
    pub requires: Vec<UserWord>,
    /// The words a formatted store's V# in a table was compiled for (`BuiltFormat`).
    pub built_formats: Vec<BuiltFormat>,
    /// Loads after a store through the same V# (`translate/order.rs`, `dispatch_overlaps`).
    pub reordered: Vec<ValueId>,
    /// The `ds_append`/`ds_consume` results: a `v_mbcnt_*` chain over one collapses to it.
    pub appends: Vec<ValueId>,
    pub draw_shared: Option<u32>, // a gfx7 draw's private data share (translate/draw_shared.rs)
    pub guarded: Vec<(ValueId, ValueId)>, // reads and their lane bits (spirv/guarded.rs)
}

impl Program {
    pub(crate) fn add_value(&mut self, ty: ValueType, kind: ValueKind) -> Result<ValueId, Error> {
        let index = u32::try_from(self.values.len())
            .map_err(|_| Error::InvalidIr("value arena exceeds u32 indices".into()))?;
        self.values.push(Value { ty, kind });
        Ok(ValueId(index))
    }

    pub fn value(&self, id: ValueId) -> Result<&Value, Error> {
        let outside = || Error::InvalidIr(format!("value {} is outside the arena", id.0));
        self.values.get(id.0 as usize).ok_or_else(outside)
    }
}
