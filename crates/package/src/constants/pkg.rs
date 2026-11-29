//! `\x7FCNT` package header field offsets and sizes (docs/02-PS4-RECOMP-STUDY.md sections 2.10 and
//! 2.12). Every multi-byte field is big-endian. One header layout serves both consoles: a PS4 `.pkg`
//! is a bare CNT header and a PS5 package embeds the same header (read through FIH).

/// The header is 0x1000 bytes; entry data starts after it.
pub const HEADER_SIZE: u64 = 0x1000;

/// Magic u32 at 0x00: `\x7FCNT`.
pub const OFFSET_MAGIC: u64 = 0x00;

/// File count u32 at 0x0C (PS4 packages carry one; PS5 embeds the same field).
pub const OFFSET_FILE_COUNT: u64 = 0x0C;

/// Entry-table entry count u32 at 0x10.
pub const OFFSET_ENTRY_COUNT: u64 = 0x10;

/// Entry-table offset u32 at 0x18.
pub const OFFSET_ENTRY_TABLE: u64 = 0x18;

/// Body offset u64 at 0x20: where the entry data starts.
pub const OFFSET_BODY: u64 = 0x20;

/// Body size u64 at 0x28.
pub const OFFSET_BODY_SIZE: u64 = 0x28;

/// Content offset u64 at 0x30.
pub const OFFSET_CONTENT: u64 = 0x30;

/// Content size u64 at 0x38.
pub const OFFSET_CONTENT_SIZE: u64 = 0x38;

/// Content id, 36 bytes of ASCII at 0x40; the title id is the 9 bytes at 0x47.
pub const OFFSET_CONTENT_ID: u64 = 0x40;
pub const CONTENT_ID_SIZE: usize = 36;
pub const TITLE_ID_OFFSET_IN_CONTENT_ID: usize = 7;
pub const TITLE_ID_SIZE: usize = 9;

/// Content flags u32 at 0x78 (patch and remaster bits live here).
pub const OFFSET_CONTENT_FLAGS: u64 = 0x78;

/// PFS image offset u64 at 0x410: where the encrypted PFS image starts.
pub const OFFSET_PFS_IMAGE_OFFSET: u64 = 0x410;

/// PFS image size u64 at 0x418.
pub const OFFSET_PFS_IMAGE_SIZE: u64 = 0x418;

/// Declared package size u64 at 0x430.
pub const OFFSET_PKG_SIZE: u64 = 0x430;

/// PFS cache size u32 at 0x43C: the decrypted-cache length derives from it.
pub const OFFSET_PFS_CACHE_SIZE: u64 = 0x43C;
