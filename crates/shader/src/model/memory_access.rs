//! The memory a compute module loads and stores while it runs. Its words and descriptors
//! aren't here: they are copied before it starts (`DispatchEntry`).

pub use super::memory_place::Place;
use super::memory_place::texel;
pub(crate) use super::memory_place::writes_memory;
use super::{DwordUpdate, Error, Operation, Program, ResourcePlan, ValueId, ValueKind};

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
    /// A texel load's own value (`ValueKind::Texel`), for `masked_loads.rs`.
    pub value: Option<ValueId>,
    /// A dword store's guard: where it runs (`dispatch_single.rs`).
    pub guard: Option<ValueId>,
    /// The module checks the access against its V#'s range itself (`Program::guarded`): its
    /// address is more than the dispatch's words and the thread's numbers make, and the check
    /// places it no more than that.
    pub guarded: bool,
}

/// Every access of a module. `live` marks the values it emits. An access with no rule is
/// refused.
pub(crate) fn accesses(
    program: &Program,
    plan: &ResourcePlan,
    live: &[bool],
) -> Result<Vec<MemoryAccess>, Error> {
    let unknown = |id: ValueId| {
        let kind = program.values.get(id.0 as usize).map(|value| &value.kind);
        let text = format!(
            "value {} ({kind:?}) isn't a buffer or an image with a rule",
            id.0
        );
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
        // A bindless table's images: one binding, its memory every image's (`table_images`).
        let table = || plan.table_images.iter().find(|table| table.value == id);
        let found = found.or_else(|| table().map(|table| table.binding));
        found.ok_or_else(|| unknown(id))
    };
    let fetched = |id: ValueId| plan.fetched.iter().find(|it| it.value == id);
    let fetched = |id: ValueId| fetched(id).map(|it| it.binding);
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
    let emitted = (program.values.iter().enumerate()).zip(live);
    let emitted = emitted.filter(|(_, live)| **live);
    for ((at, value), _) in emitted {
        let (binding, place) = match &value.kind {
            // A formatted load reads anywhere in its copy (`dispatch_fetched.rs`).
            ValueKind::BufferWord { buffer: from, .. } if fetched(*from).is_some() => {
                (fetched(*from).ok_or_else(|| unknown(*from))?, Place::Image)
            }
            ValueKind::BufferWord {
                buffer: from,
                dword,
            } => {
                let mut reads = program.byte_reads.iter();
                // A dword the module checks itself is placed by the number it checks.
                let mut bounded = program.bounded.iter();
                let placed = bounded
                    .find(|(read, _)| read == dword)
                    .map(|(_, placed)| placed);
                let place = match reads.find(|read| read.dword == *dword) {
                    Some(read) => Place::Bytes(read.byte, read.count),
                    None => Place::Dword(*placed.unwrap_or(dword)),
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
            value: matches!(place, Place::Texel(..)).then_some(ValueId(at as u32)),
            guard: None,
            guarded: place
                .value()
                .is_some_and(|id| program.guarded.contains(&id)),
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
                value: None,
                guard: None,
                guarded: false,
            });
            continue;
        }
        let Operation::StoreDword {
            resource,
            byte_offset,
            value,
            update,
            guard,
        } = operation
        else {
            return Err(Error::Dispatch(format!("{operation:?} has no rule")));
        };
        let byte = *byte_offset;
        let slot = program.slots.iter().find(|slot| slot.place == byte);
        let (place, record) = match (update, slot) {
            (
                Some(DwordUpdate {
                    part: Some(bytes), ..
                }),
                _,
            ) => (Place::Part(byte, *bytes), record(byte)),
            (Some(update), _) => {
                let place = Place::Update {
                    op: update.op,
                    byte,
                    inside: update.inside,
                    indexed: update.indexed,
                    value: *value,
                    result: update.result,
                };
                (place, None)
            }
            (None, Some(slot)) => {
                let (result, plus) = (slot.result, slot.plus);
                (Place::Slot { byte, result, plus }, record(byte))
            }
            (None, None) => (Place::Byte(byte), record(byte)),
        };
        found.push(MemoryAccess {
            binding: buffer(*resource)?,
            stores: true,
            place,
            record,
            scalar: false,
            value: None,
            guard: *guard,
            guarded: program.guarded.contains(&byte),
        });
    }
    Ok(found)
}
