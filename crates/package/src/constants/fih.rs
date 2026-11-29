//! `\x7FFIH` finalized-image header offsets (docs/02 section 2.10). Every multi-byte field is
//! little-endian; the CNT container it points at is big-endian (`constants::pkg`).

/// The header is 0x100 bytes; nothing beyond it is part of the FIH itself.
pub const HEADER_SIZE: u64 = 0x100;

/// Signed-byte u8 at 0x05: 0x00 marks a debug or fake-signed image.
pub const SIGNED_BYTE_DEBUG: u8 = 0x00;

/// Signed-byte u8 at 0x05: 0x80 marks a retail image; retail packages are refused by name.
pub const SIGNED_BYTE_RETAIL: u8 = 0x80;

/// Format version u16 at 0x06.
pub const OFFSET_FORMAT_VERSION: u64 = 0x06;

/// Signed byte u8 at 0x05.
pub const OFFSET_SIGNED_BYTE: u64 = 0x05;

/// PFS segment offset u64 at 0x10: where the outer PFS starts in the package.
pub const OFFSET_PFS_OFFSET: u64 = 0x10;

/// PFS segment size u64 at 0x18.
pub const OFFSET_PFS_SIZE: u64 = 0x18;

/// Outer PFS superblock offset u64 at 0x20.
pub const OFFSET_SUPERBLOCK: u64 = 0x20;

/// CNT container offset u64 at 0x58: where the embedded `\x7FCNT` starts.
pub const OFFSET_CNT: u64 = 0x58;
