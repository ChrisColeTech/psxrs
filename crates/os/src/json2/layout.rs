//! What the title sees of libSceJson2's objects, and the library's own blocks.
//!
//! reference-matched (the guest-visible part): a `Value` is 0x20 bytes, its parent at +0, its
//! payload (a bool byte, an integer, a double, or a `String*`/`Array*`/`Object*`) at +0x10 and
//! its type at +0x1c; a `String`, an `Array` and an `Object` are one pointer each (8 bytes) and
//! an object's `Pair` is its key `String`, 8 reserved bytes and its `Value` at +0x10 (rps5e
//! `ps5hle/src/json.rs:8-14`; AnyPS5 `libSceJson2/include/Api.hpp:24-55`, its static asserts
//! `Export.cpp:71-75`). A `MemAllocator`'s vtable holds the two destructors, then
//! `allocate(size, user)`, `deallocate(pointer, user)` and `notifyError(error, size, user)`
//! (AnyPS5 `Export.cpp:218-245`); an `InitParameter` is the allocator, the user data and the
//! file buffer size (`Api.hpp:63-67`); an `Initializer`'s first byte says whether it
//! initialized the library (`Export.cpp:2807-2862`). Error codes: `Export.cpp:32-37`.
//!
//! What a `String`, `Array` or `Object` points to is opaque on the console (a title reaches it
//! only through the library), so its layout here is this library's own. Every block comes from
//! the title's allocator:
//!
//! - a text: `+0` its length, `+8` its bytes, NUL-ended; a `String` points to the bytes, and a
//!   `String` that points nowhere is the empty text;
//! - a container's storage (`Array` and `Object` point to it; none until it is made): `+0` the
//!   first link, `+8` the last, `+0x10` the count, `+0x18` the `Value` that holds it, which is
//!   every child's parent (0 for an `Object` the title holds itself);
//! - an array link: `+0` the next link, `+8` the element's `Value`;
//! - an object link: `+0` the next link, `+8` the `Pair`; links are kept in key order (byte
//!   order, as `strcmp`), so a member's address never changes while it lives;
//! - a `Value` holding a string, array or object points to an 8-byte `String`, `Array` or
//!   `Object` of its own.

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

/// The `String`, `Array` or `Object` a `Value` points to.
pub(super) const HANDLE_SIZE: u64 = 8;
pub(super) const TEXT_HEADER: u64 = 8;
pub(super) const STORAGE_SIZE: u64 = 0x20;
pub(super) const STORAGE_LAST: u64 = 8;
pub(super) const STORAGE_COUNT: u64 = 0x10;
pub(super) const STORAGE_OWNER: u64 = 0x18;
pub(super) const ARRAY_LINK_SIZE: u64 = 0x28;
pub(super) const ARRAY_LINK_VALUE: u64 = 8;
pub(super) const OBJECT_LINK_SIZE: u64 = 0x38;
pub(super) const OBJECT_LINK_KEY: u64 = 8;
pub(super) const OBJECT_LINK_VALUE: u64 = 0x18;

/// The library's own data, one mapped page: the base class's vtable (offset to top, type
/// information, five slots), the shared null `Value`, a zero (also the empty text), and the
/// shared empty `String`, `Array` and `Object` (each pointing nowhere).
pub(super) const STATICS_SIZE: u64 = 0x4000;
pub(super) const STATIC_VTABLE: u64 = 0x10;
pub(super) const STATIC_NULL_VALUE: u64 = 0x40;
pub(super) const STATIC_ZERO: u64 = 0x60;
pub(super) const STATIC_EMPTY_STRING: u64 = 0x68;
pub(super) const STATIC_EMPTY_ARRAY: u64 = 0x70;
pub(super) const STATIC_EMPTY_OBJECT: u64 = 0x78;

/// Nesting a document may have.
pub(super) const MAX_DEPTH: usize = 512;
/// The longest text one call reads from the title.
pub(super) const MAX_TEXT: u64 = 0x4000_0000;
/// The most children a container is walked for.
pub(super) const MAX_CHILDREN: u64 = 0x100_0000;

/// A `Value`'s bytes.
pub(super) fn value_bytes(parent: u64, kind: u32, payload: u64) -> [u8; VALUE_SIZE as usize] {
    let mut bytes = [0; VALUE_SIZE as usize];
    bytes[..8].copy_from_slice(&parent.to_le_bytes());
    bytes[0x10..0x18].copy_from_slice(&payload.to_le_bytes());
    bytes[VALUE_TYPE..].copy_from_slice(&kind.to_le_bytes());
    bytes
}
