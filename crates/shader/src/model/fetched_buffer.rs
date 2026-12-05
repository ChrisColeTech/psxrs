//! One formatted load's memory, for one draw.

use std::ops::RangeInclusive;

use super::{BufferShape, Error, Input, RangeCheck, ValueId};
use crate::constants::gfx10::ADDRESS_HIGH_MASK;
use crate::constants::{BUFFER_STRIDE_MASK, BUFFER_STRIDE_SHIFT, DWORD_BYTES, MAX_FETCH_ALIGNMENT};

/// The words a draw supplies for each formatted load, in the order they are stored in.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FetchedWord {
    /// How many bytes into its binding the buffer starts.
    Start,
    /// From the V#.
    Stride,
    Records,
}

impl FetchedWord {
    /// How many there are.
    pub const COUNT: usize = 3;
}

/// A formatted load as the program makes it: the values of its V#'s four words, its record
/// index, its scalar offset, and the instruction's own offset.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FormattedLoad {
    pub descriptor: [ValueId; 4],
    pub index: ValueId,
    pub scalar_offset: ValueId,
    pub offset: u16,
}

/// Where a record index comes from: `input`, which Vulkan supplies and which includes its
/// own first vertex or instance, plus `base`, which the program adds from the draw's words.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IndexSource {
    pub input: Input,
    pub base: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FetchedBuffer {
    pub shape: BufferShape,
    pub descriptor: [u32; 4],
    pub offset: u32,
    pub scalar_offset: u32,
    /// `None` when the index is more than an input and a base. Any index is possible then.
    pub index: Option<IndexSource>,
}

impl FetchedBuffer {
    /// The address the V# describes. It need not be aligned to anything.
    pub fn address(&self) -> u64 {
        let [low, high, ..] = self.descriptor;
        u64::from(high & ADDRESS_HIGH_MASK) << u32::BITS | u64::from(low)
    }

    pub fn stride(&self) -> u32 {
        self.descriptor[1] >> BUFFER_STRIDE_SHIFT & BUFFER_STRIDE_MASK
    }

    pub fn records(&self) -> u32 {
        self.descriptor[2]
    }

    /// The largest record index, when the draw's `VertexIndex` and `InstanceIndex` values lie
    /// in these ranges.
    fn last_index(&self, vertices: &RangeInclusive<u32>, instances: &RangeInclusive<u32>) -> u32 {
        let (range, base) = match self.index {
            Some(IndexSource {
                input: Input::VertexId,
                base,
            }) => (vertices, base),
            Some(IndexSource {
                input: Input::InstanceId,
                base,
            }) => (instances, base),
            _ => return u32::MAX,
        };
        let first = range.start().wrapping_add(base);
        let last = range.end().wrapping_add(base);
        // A range that wraps passes the largest index on its way.
        if first <= last { last } else { u32::MAX }
    }

    /// How many bytes from `address()` on the draw's loads can read: 0 when all of them are
    /// out of range. **The draw must bind all of them.** Some can be past the V#'s records,
    /// because not every range check stops a load at the last one.
    pub fn reach(
        &self,
        vertices: &RangeInclusive<u32>,
        instances: &RangeInclusive<u32>,
    ) -> Result<u32, Error> {
        let bytes = u64::from(self.shape.format()?.bytes());
        let end = u64::from(self.offset) + bytes;
        let (stride, records) = (u64::from(self.stride()), u64::from(self.records()));
        let scalar = u64::from(self.scalar_offset);
        let mut last = u64::from(self.last_index(vertices, instances));
        let possible = match self.shape.range() {
            RangeCheck::Structured => records != 0 && end <= stride,
            RangeCheck::Index | RangeCheck::NotEmpty => records != 0,
            RangeCheck::Raw => scalar + end <= records,
        };
        if !possible {
            return Ok(0);
        }
        if matches!(
            self.shape.range(),
            RangeCheck::Structured | RangeCheck::Index
        ) {
            last = last.min(records - 1);
        }
        let reach = last * stride + scalar + end;
        // The module counts bytes in 32 bits, from the start of the binding.
        match u32::try_from(reach + u64::from(MAX_FETCH_ALIGNMENT)) {
            Ok(_) => Ok(reach as u32),
            Err(_) => Err(Error::FetchReach {
                address: self.address(),
                bytes: reach,
            }),
        }
    }

    /// The load's three words in the module's word block, when its binding starts `before`
    /// bytes before `address()`. The binding ends at the next whole dword after the reach,
    /// and has at least one dword.
    pub fn words(&self, before: u32) -> Result<[u32; 3], Error> {
        if before >= MAX_FETCH_ALIGNMENT {
            return Err(Error::InvalidMetadata(
                "a formatted load's binding starts too far before its buffer",
            ));
        }
        Ok([before, self.stride(), self.records()])
    }

    /// How long a binding that starts `before` bytes before `address()` has to be.
    pub fn binding_bytes(before: u32, reach: u32) -> u32 {
        (before + reach)
            .next_multiple_of(DWORD_BYTES as u32)
            .max(DWORD_BYTES as u32)
    }
}
