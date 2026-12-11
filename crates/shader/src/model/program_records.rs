//! What a compute module records for its dispatches beside its IR (`Program`).

use super::{TexelAtomic, ValueId, WordPath};

/// An atomic update of a buffer dword (`Operation::StoreDword`): `op` combines the dword with
/// the value. `result`, a `ValueKind::UpdateResult`, is the dword it found, when the program
/// reads it (`glc`), and 0 where it didn't run. The store's guard includes the console's range
/// rule for the V# (`translate/gfx10/buffer_atomic.rs`), over `inside`, the offset inside the
/// record (with `indexed`, the record's index is `idxen`'s; else it is 0 and `inside` the byte
/// address). The dispatch's check matches that rule to each V# (`dispatch_updates.rs`).
///
/// `part` is `Some(bytes)` for one of the two updates (`And` with the inverted mask, then `Or`
/// with the element) of a store of a sub-dword element: the dword's byte address is the
/// element's own, `bytes` its width, and the store has no range rule of the module's (the
/// dispatch's check proves the element inside its binding, as it does a dword store).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DwordUpdate {
    pub op: TexelAtomic,
    pub result: Option<ValueId>,
    pub inside: ValueId,
    pub indexed: bool,
    pub part: Option<u8>,
}

/// A dword stored with `idxen` at a slot a counter gave: the record's index is `result` (what
/// a buffer `add` with `glc` found), plus `plus` when there is one. The store's guard includes
/// the console's range rule for its V# (`translate/gfx10/slot_store.rs`); the dispatch's check
/// shows that no two threads get one slot (`dispatch_slots.rs`). `place` is the store's byte.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SlotStore {
    pub place: ValueId,
    pub result: ValueId,
    pub plus: Option<ValueId>,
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

/// A formatted store whose V# is in a table the dispatch's user data points to: the store at
/// byte `offset` was compiled for a V# whose second word's swizzle bit and whole
/// fourth word are `words` (`ShaderRegisters::store_formats`). The dispatch reads those words
/// at `location`, the V#'s first word, and needs another module when they differ.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuiltFormat {
    pub offset: usize,
    pub location: WordPath,
    pub words: [u32; 2],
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
