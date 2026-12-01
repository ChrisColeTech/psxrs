//! What the title sees of libSceJson2's objects, and the library's own blocks.
//!
//! reference-matched (the guest-visible part): a `Value` is 0x20 bytes, its parent at +0, its
//! payload (a bool byte, an integer, a double, or a `String*`/`Array*`/`Object*`) at +0x10 and
//! its type at +0x1c (rps5e `ps5hle/src/json.rs:8-14`; AnyPS5 `libSceJson2/include/Api.hpp:
//! 40-55`). A `MemAllocator`'s vtable holds the two destructors, then `allocate(size, user)`,
//! `deallocate(pointer, user)` and `notifyError(error, size, user)` (AnyPS5 `Export.cpp:
//! 218-245`); an `InitParameter` is the allocator, the user data and the file buffer size
//! (`Api.hpp:63-67`); an `Initializer`'s first byte says whether it initialized the library
//! (`Export.cpp:2807-2862`). Error codes: `Export.cpp:32-37`.
//!
//! The blocks behind a `String`, `Array` or `Object` are opaque on the console (a title
//! reaches them only through the library), so their layout here is this library's own:
//!
//! - string: `+0` the text's address (the `String` object itself), `+8` the text, NUL-ended;
//! - array: `+0` the first element's address, `+8` the count, `+0x10` the `Value`s;
//! - object: `+0` the first member's address, `+8` the count, `+0x10` the block's size,
//!   `+0x18` the members (`+0` the key's text address, so a key is a `String`; `+0x10` the
//!   `Value`), then the keys' texts.

pub(super) const LIBRARY: &str = "libSceJson2";

pub(super) const VALUE_SIZE: u64 = 0x20;
pub(super) const VALUE_PAYLOAD: u64 = 0x10;
pub(super) const VALUE_TYPE: usize = 0x1c;

pub(super) const TYPE_NULL: u32 = 0;
pub(super) const TYPE_BOOLEAN: u32 = 1;
pub(super) const TYPE_INTEGER: u32 = 2;
pub(super) const TYPE_UINTEGER: u32 = 3;
pub(super) const TYPE_REAL: u32 = 4;
pub(super) const TYPE_STRING: u32 = 5;
pub(super) const TYPE_ARRAY: u32 = 6;
pub(super) const TYPE_OBJECT: u32 = 7;

pub(super) const PARSE_ERROR: u64 = 0x8084_8101;
pub(super) const OUT_OF_MEMORY: u64 = 0x8084_8102;
pub(super) const NOT_INITIALIZED: u64 = 0x8084_8110;
pub(super) const ALREADY_INITIALIZED: u64 = 0x8084_8111;
pub(super) const INVALID_ARGUMENT: u64 = 0x8084_8120;

/// Slots of a `MemAllocator`'s vtable, after the two destructors.
pub(super) const SLOT_ALLOCATE: u64 = 2;
pub(super) const SLOT_DEALLOCATE: u64 = 3;
pub(super) const SLOT_NOTIFY_ERROR: u64 = 4;

pub(super) const STRING_TEXT: u64 = 8;
pub(super) const ARRAY_ELEMENTS: u64 = 0x10;
pub(super) const OBJECT_MEMBERS: u64 = 0x18;
pub(super) const MEMBER_SIZE: u64 = 0x30;
pub(super) const MEMBER_VALUE: u64 = 0x10;

/// The library's own data, one mapped page: the base class's vtable (offset to top, type
/// information, five slots), the shared null `Value`, a zero that is also the empty text,
/// and the shared empty `String`.
pub(super) const STATICS_SIZE: u64 = 0x4000;
pub(super) const STATIC_VTABLE: u64 = 0x10;
pub(super) const STATIC_NULL_VALUE: u64 = 0x40;
pub(super) const STATIC_ZERO: u64 = 0x60;
pub(super) const STATIC_EMPTY_STRING: u64 = 0x68;

/// Nesting a document may have.
pub(super) const MAX_DEPTH: usize = 512;
/// The longest text one call reads from the title.
pub(super) const MAX_TEXT: u64 = 0x4000_0000;

/// A `Value`'s bytes.
pub(super) fn value_bytes(parent: u64, kind: u32, payload: u64) -> [u8; VALUE_SIZE as usize] {
    let mut bytes = [0; VALUE_SIZE as usize];
    bytes[..8].copy_from_slice(&parent.to_le_bytes());
    bytes[0x10..0x18].copy_from_slice(&payload.to_le_bytes());
    bytes[VALUE_TYPE..].copy_from_slice(&kind.to_le_bytes());
    bytes
}
