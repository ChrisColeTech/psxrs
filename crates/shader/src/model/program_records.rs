//! What a compute module records for its dispatches beside its IR (`Program`).

use super::ValueId;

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

/// A dword a load reads for `count` bytes from `byte` on, which needn't be a whole dword: a
/// typed element's part. The check bounds those bytes, up to the end of the dword holding the
/// last one, whatever the alignment; `dword` (`byte >> 2` or the next one) is only known to it
/// for whole dwords.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteRead {
    pub dword: ValueId,
    pub byte: ValueId,
    pub count: u8,
}
