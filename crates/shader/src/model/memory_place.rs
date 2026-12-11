//! Where in its binding a compute module's access is (`memory_access.rs`).

use super::{Error, Operation, TexelAtomic, ValueId};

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

/// Where in its binding an access is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Place {
    /// Dword number `0`.
    Dword(ValueId),
    /// A dword, from byte `0` on.
    Byte(ValueId),
    /// A loaded dword, read for `1` bytes from byte `0` on (`ByteRead`).
    Bytes(ValueId, u8),
    /// A sub-dword element of `1` bytes stored at byte `0` by two masked updates
    /// (`DwordUpdate::part`), inside one dword.
    Part(ValueId, u8),
    /// Anywhere in an image.
    Image,
    /// The texel at these coordinates (one to three), at a mip level when one is named.
    Texel([Option<ValueId>; 3], Option<ValueId>),
    /// The texel an image atomic combines with a word, at these coordinates.
    Atomic([Option<ValueId>; 3]),
    /// The dword a buffer atomic updates with `op`, from byte `byte` on, where the module's
    /// guard holds (`DwordUpdate`): `inside` is the offset in its record, `indexed` whether
    /// it has one. `value` is the word it combines, `result` what it found (`glc`).
    Update {
        op: TexelAtomic,
        byte: ValueId,
        inside: ValueId,
        indexed: bool,
        value: ValueId,
        result: Option<ValueId>,
    },
    /// A dword stored at a slot a counter gave (`SlotStore`), from byte `byte` on: the
    /// record's index is the update result `result` plus `plus`.
    Slot {
        byte: ValueId,
        result: ValueId,
        plus: Option<ValueId>,
    },
}

impl Place {
    pub(super) fn value(self) -> Option<ValueId> {
        match self {
            Self::Dword(id) | Self::Byte(id) | Self::Bytes(id, _) | Self::Part(id, _) => Some(id),
            Self::Image | Self::Texel(..) | Self::Atomic(_) => None,
            Self::Update { .. } | Self::Slot { .. } => None,
        }
    }

    /// Every value the place is made from (a slot's: the word added to the result).
    pub(super) fn values(self) -> impl Iterator<Item = ValueId> {
        let (coordinates, level) = match self {
            Self::Texel(coordinates, level) => (coordinates, level),
            Self::Atomic(coordinates) => (coordinates, None),
            Self::Update {
                byte,
                inside,
                value,
                ..
            } => ([Some(byte), Some(inside), Some(value)], None),
            Self::Slot { plus, .. } => ([plus, None, None], None),
            _ => ([None; 3], None),
        };
        self.value()
            .into_iter()
            .chain(coordinates.into_iter().flatten())
            .chain(level)
    }
}

/// A texel access's coordinates as a place.
pub(super) fn texel(coordinates: &[ValueId]) -> Result<[Option<ValueId>; 3], Error> {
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
