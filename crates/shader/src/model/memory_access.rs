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
    /// Anywhere in an image.
    Image,
    /// The texel at these coordinates (one to three).
    Texel([Option<ValueId>; 3]),
}

impl Place {
    pub(super) fn value(self) -> Option<ValueId> {
        match self {
            Self::Dword(id) | Self::Byte(id) => Some(id),
            Self::Image | Self::Texel(_) => None,
        }
    }

    /// Every value the place is made from.
    pub(super) fn values(self) -> impl Iterator<Item = ValueId> {
        let coordinates = match self {
            Self::Texel(coordinates) => coordinates,
            _ => [None; 3],
        };
        self.value()
            .into_iter()
            .chain(coordinates.into_iter().flatten())
    }
}

/// A store's coordinates as a place.
fn texel(coordinates: &[ValueId]) -> Result<[Option<ValueId>; 3], Error> {
    let mut place = [None; 3];
    if coordinates.is_empty() || coordinates.len() > place.len() {
        let text = format!("a texel store with {} coordinates", coordinates.len());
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
        found.map(|image| image.binding).ok_or_else(|| unknown(id))
    };
    let record = |place: ValueId| {
        let mut records = program.records.iter();
        let found = records.find(|record| record.place == place);
        found.map(|record| (record.index, record.inside))
    };
    let mut found = Vec::new();
    let emitted = program.values.iter().zip(live).filter(|(_, live)| **live);
    for (value, _) in emitted {
        let (binding, place) = match &value.kind {
            ValueKind::BufferWord {
                buffer: from,
                dword,
            } => (buffer(*from)?, Place::Dword(*dword)),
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
        });
    }
    for operation in program.block.iter().filter(|effect| writes_memory(effect)) {
        if let Operation::StoreTexel {
            image: stored,
            coordinates,
            ..
        } = operation
        {
            found.push(MemoryAccess {
                binding: image(*stored)?,
                stores: true,
                place: Place::Texel(texel(coordinates)?),
                record: None,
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
        });
    }
    Ok(found)
}
