//! The guest map (docs/waves/RDNA.md batch 12): how a compute module finds the device address
//! of a guest dword it reads through a pointer in VGPRs. One storage buffer of 32-bit words:
//! a header, a directory of 1 GiB entries over the PS5's span, a slot of two words per 64 KiB
//! granule of each GiB that has a view, then a "read" bit and a "wanted" bit per slot.

/// The word the module ORs its findings into.
pub const STATUS: u32 = 0;
/// A word every lane may load through a pointer, when its own dword can't be read.
pub const SPARE: u32 = 1;
/// The device address of `SPARE`, low word then high word.
pub const SPARE_ADDRESS: u32 = 2;
/// How many slots there are.
pub const SLOT_COUNT: u32 = 4;
/// Where the directory starts.
pub const DIRECTORY: u32 = 8;
/// The directory's entries: 1 GiB each over 8.5 TiB, the PS5's span (W-ABI).
pub const DIRECTORY_ENTRIES: u32 = 8_704;
/// Where the slots start: two words each, the device address of the granule's first byte, low
/// word then high word, both 0 when it isn't imported. The read bits follow the slots, and the
/// wanted bits follow those, a word per 32 slots each.
pub const SLOTS: u32 = DIRECTORY + DIRECTORY_ENTRIES;

/// `STATUS`: a lane read a dword no view holds (the console's GPU would fault).
pub const UNMAPPED: u32 = 1;
/// `STATUS`: a lane read a dword in a view that isn't imported yet.
pub const WANTED: u32 = 2;
/// `STATUS`: a lane read through a V# loaded at run time whose shape no rule reads
/// (`ValueKind::GuestBufferWord`): swizzled, the lane added to the index, not a buffer's type,
/// or a base that isn't a multiple of four.
pub const UNRULED: u32 = 4;

/// A granule's bits: 64 KiB, the views' granularity.
pub const GRANULE_SHIFT: u32 = 16;
/// A directory entry's bits: 1 GiB.
pub const GIB_SHIFT: u32 = 30;
/// Granules in a GiB.
pub const GRANULES_PER_GIB: u32 = 1 << (GIB_SHIFT - GRANULE_SHIFT);

/// How many words the map takes for `slots` slots.
pub const fn words(slots: u32) -> u32 {
    SLOTS + 2 * slots + 2 * slots.div_ceil(u32::BITS)
}

/// Where the read bits start, for `slots` slots.
pub const fn read_bits(slots: u32) -> u32 {
    SLOTS + 2 * slots
}

/// Where the wanted bits start, for `slots` slots.
pub const fn wanted_bits(slots: u32) -> u32 {
    read_bits(slots) + slots.div_ceil(u32::BITS)
}
