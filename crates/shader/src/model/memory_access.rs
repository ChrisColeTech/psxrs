//! The memory a compute module loads and stores while it runs. Its words and descriptors
//! aren't here: they are copied before it starts (`DispatchEntry`).

use super::{Error, Operation, Program, ResourcePlan, ValueId, ValueKind};

/// Where in its binding an access is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Place {
    /// Dword number `0`.
    Dword(ValueId),
    /// A dword, from byte `0` on.
    Byte(ValueId),
    /// A loaded dword, read for `1` bytes from byte `0` on (`ByteRead`).
    Bytes(ValueId, u8),
    /// Anywhere in an image.
    Image,
    /// The texel at these coordinates (one to three), at a mip level when one is named.
    Texel([Option<ValueId>; 3], Option<ValueId>),
    /// The texel an image atomic combines with a word, at these coordinates.
    Atomic([Option<ValueId>; 3]),
}

impl Place {
    pub(super) fn value(self) -> Option<ValueId> {
        match self {
            Self::Dword(id) | Self::Byte(id) | Self::Bytes(id, _) => Some(id),
            Self::Image | Self::Texel(..) | Self::Atomic(_) => None,
        }
    }

    /// Every value the place is made from.
    pub(super) fn values(self) -> impl Iterator<Item = ValueId> {
        let (coordinates, level) = match self {
            Self::Texel(coordinates, level) => (coordinates, level),
            Self::Atomic(coordinates) => (coordinates, None),
            _ => ([None; 3], None),
        };
        self.value()
            .into_iter()
            .chain(coordinates.into_iter().flatten())
            .chain(level)
    }
}

/// A texel access's coordinates as a place.
fn texel(coordinates: &[ValueId]) -> Result<[Option<ValueId>; 3], Error> {
    let mut place = [None; 3];
    if coordinates.is_empty() || coordinates.len() > place.len() {
        let text = format!("a texel access with {} coordinates", coordinates.len());
        return Err(Error::Dispatch(text));
    }
    for (slot, coordinate) in place.iter_mut().zip(coordinates) {
        *slot = Some(*coordinate);
    }
    Ok(place)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryAccess {
    /// The buffer's or the image's binding in `ResourcePlan`.
    pub binding: u32,
    pub stores: bool,
    pub place: Place,
    /// With `idxen`: the record's index and the dword's first byte inside it.
    pub record: Option<(ValueId, ValueId)>,
    /// An `s_buffer_load`'s dword (`Program::scalar`): no record rule.
    pub scalar: bool,
}

/// Whether an operation may write memory. Every one but these counts, one added later
/// included. The group's shared memory isn't the console's memory: no binding is it.
pub(crate) fn writes_memory(operation: &Operation) -> bool {
    !matches!(
        operation,
        Operation::Export { .. }
            | Operation::Discard { .. }
            | Operation::Shared { .. }
            | Operation::Barrier { .. }
            | Operation::End
    )
}

/// Every access of a module. `live` marks the values it emits. An access with no rule is
/// refused.
pub(crate) fn accesses(
    program: &Program,
    plan: &ResourcePlan,
    live: &[bool],
) -> Result<Vec<MemoryAccess>, Error> {
    let unknown = |id: ValueId| {
        let text = format!("value {} isn't a buffer or an image with a rule", id.0);
        Error::Dispatch(text)
    };
    let buffer = |id: ValueId| {
        let found = plan.buffers.iter().find(|buffer| buffer.value == id);
        let found = found.map(|buffer| buffer.binding);
        let built = || plan.built.iter().find(|buffer| buffer.value == id);
        let found = found.or_else(|| built().map(|buffer| buffer.binding));
        found.ok_or_else(|| unknown(id))
    };
    let image = |id: ValueId| {
        let found = plan.images.iter().find(|image| image.value == id);
        let found = found.map(|image| image.binding);
        let built = || plan.built_images.iter().find(|image| image.value == id);
        let found = found.or_else(|| built().map(|image| image.binding));
        found.ok_or_else(|| unknown(id))
    };
    let record = |place: ValueId| {
        let mut records = program.records.iter();
        let found = records.find(|record| record.place == place);
        found.map(|record| (record.index, record.inside))
    };
    // A texel read of an image the module stores to is at its texel: the check compares it
    // with the stores' (`dispatch_races.rs`).
    let stored = |id: ValueId| {
        let stores = |effect: &Operation| matches!(effect, Operation::StoreTexel { image, .. } if *image == id);
        program.block.iter().any(stores)
    };
    let mut found = Vec::new();
    let emitted = program.values.iter().zip(live).filter(|(_, live)| **live);
    for (value, _) in emitted {
        let (binding, place) = match &value.kind {
            ValueKind::BufferWord {
                buffer: from,
                dword,
            } => {
                let mut reads = program.byte_reads.iter();
                let place = match reads.find(|read| read.dword == *dword) {
                    Some(read) => Place::Bytes(read.byte, read.count),
                    None => Place::Dword(*dword),
                };
                (buffer(*from)?, place)
            }
            ValueKind::Texel {
                image: from,
                coordinates,
                lod,
            } if stored(*from) => (image(*from)?, Place::Texel(texel(coordinates)?, *lod)),
            ValueKind::Sample { image: from, .. } | ValueKind::Texel { image: from, .. } => {
                (image(*from)?, Place::Image)
            }
            ValueKind::VertexInput { .. } => {
                return Err(Error::Dispatch("a dispatch has no vertex input".into()));
            }
            _ => continue,
        };
        found.push(MemoryAccess {
            binding,
            stores: false,
            place,
            record: place.value().and_then(record),
            scalar: place.value().is_some_and(|id| program.scalar.contains(&id)),
        });
    }
    for operation in program.block.iter().filter(|effect| writes_memory(effect)) {
        let texel_access = match operation {
            Operation::StoreTexel {
                image: to,
                coordinates,
                level,
                ..
            } => Some((*to, Place::Texel(texel(coordinates)?, *level))),
            Operation::AtomicTexel {
                image: at,
                coordinates,
                ..
            } => Some((*at, Place::Atomic(texel(coordinates)?))),
            _ => None,
        };
        if let Some((at, place)) = texel_access {
            found.push(MemoryAccess {
                binding: image(at)?,
                stores: true,
                place,
                record: None,
                scalar: false,
            });
            continue;
        }
        let Operation::StoreDword {
            resource,
            byte_offset,
            ..
        } = operation
        else {
            return Err(Error::Dispatch(format!("{operation:?} has no rule")));
        };
        found.push(MemoryAccess {
            binding: buffer(*resource)?,
            stores: true,
            place: Place::Byte(*byte_offset),
            record: record(*byte_offset),
            scalar: false,
        });
    }
    Ok(found)
}
