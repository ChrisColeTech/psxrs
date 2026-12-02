//! One buffer access's memory, for one dispatch. Its index can be any number, so what it can
//! reach comes from its V#'s range check alone.

use super::{Error, FetchedBuffer, RangeCheck};
use crate::constants::{DWORD_BYTES, MAX_FETCH_ALIGNMENT};

/// What an access moves.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BufferElement {
    /// One element in the V#'s format, which is in range as a whole.
    Formatted,
    /// This many dwords. Each one is in range or not on its own, and the low two bits of its
    /// offset from the V#'s address don't count.
    Dwords(u8),
}

/// How a program accesses a buffer.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct BufferAccess {
    pub element: BufferElement,
    pub stores: bool,
    /// Whether the index comes from a register. Otherwise it is 0.
    pub indexed: bool,
    /// Whether a vector register adds to the offset, which can then be any number.
    pub any_offset: bool,
}

impl BufferAccess {
    /// A vertex program's load, the only kind `FetchedBuffer` describes by itself.
    pub const FETCH: Self = Self {
        element: BufferElement::Formatted,
        stores: false,
        indexed: true,
        any_offset: false,
    };
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DispatchBuffer {
    /// The V#, its shape and the offsets. Use `reach` below, not its own.
    pub buffer: FetchedBuffer,
    pub access: BufferAccess,
}

impl DispatchBuffer {
    /// How many bytes from the V#'s address on the access can touch, whatever its registers
    /// hold: 0 when it is always out of range. **The dispatch must bind all of them.** An
    /// access that its range check doesn't limit is refused.
    pub fn reach(&self) -> Result<u32, Error> {
        let Self { buffer, access } = self;
        let (stride, records) = (u64::from(buffer.stride()), u64::from(buffer.records()));
        let scalar = u64::from(buffer.scalar_offset);
        let offset = u64::from(buffer.offset);
        let (bytes, count) = match access.element {
            BufferElement::Formatted => (u64::from(buffer.shape.format()?.bytes()), 1),
            BufferElement::Dwords(count) => (DWORD_BYTES as u64, u64::from(count)),
        };
        let range = buffer.shape.range();
        // Each range check limits the index, or the offset inside a record, or both.
        let last = match range {
            _ if records == 0 => return Ok(0),
            _ if !access.indexed || stride == 0 => Some(0),
            RangeCheck::Structured | RangeCheck::Index => Some(records - 1),
            RangeCheck::NotEmpty | RangeCheck::Raw => None,
        };
        let room = match range {
            RangeCheck::Structured => Some(stride),
            RangeCheck::Raw => Some(records.saturating_sub(scalar)),
            RangeCheck::Index | RangeCheck::NotEmpty => None,
        };
        let end = match (access.any_offset, room) {
            // The furthest end of an element that is in range.
            (false, _) => (1..=count)
                .map(|number| offset + number * bytes)
                .filter(|end| room.is_none_or(|room| *end <= room))
                .max(),
            (true, Some(room)) => Some(room).filter(|room| *room >= bytes),
            (true, None) => return Err(self.unlimited()),
        };
        let Some(end) = end else {
            return Ok(0);
        };
        let reach = last.ok_or_else(|| self.unlimited())? * stride + scalar + end;
        // The module counts bytes in 32 bits, from the start of the binding. A dword access
        // can start up to three bytes before its end, never past it.
        match u32::try_from(reach + u64::from(MAX_FETCH_ALIGNMENT)) {
            Ok(_) => Ok(reach as u32),
            Err(_) => Err(Error::FetchReach {
                address: buffer.address(),
                bytes: reach,
            }),
        }
    }

    fn unlimited(&self) -> Error {
        Error::FetchReach {
            address: self.buffer.address(),
            bytes: u64::MAX,
        }
    }
}
