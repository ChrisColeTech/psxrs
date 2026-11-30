//! `sce_sys/playgo-chunk.dat` layout: shadPS4Plus `core/file_format/playgo_chunk.h:13-90`
//! (reference-matched), checked against the DUMPS titles' files (Estival: 848 bytes, header
//! 0x100, ten 32-byte chunk attributes at 0x100, two 16-byte mchunk attributes at 0x2c0).

/// The fixed header, ending with the eight (offset, length) table descriptors.
pub const HEADER_SIZE: usize = 0x100;
/// The u16 chunk count.
pub const CHUNK_COUNT: usize = 0x0a;
/// The u16 mchunk count.
pub const MCHUNK_COUNT: usize = 0x0c;
/// The u32 file size the header declares; 0 means the title does not use PlayGo.
pub const FILE_SIZE: usize = 0x10;
/// The first (offset u32, length u32) table descriptor; each is 8 bytes.
pub const TABLES: usize = 0xc0;
/// Descriptor indexes: chunk attributes, chunk mchunk lists, chunk labels, mchunk attributes.
pub const CHUNK_ATTRS: usize = 0;
pub const CHUNK_MCHUNKS: usize = 1;
pub const CHUNK_LABELS: usize = 2;
pub const MCHUNK_ATTRS: usize = 3;

/// One chunk attribute entry and its fields.
pub const CHUNK_ATTR_SIZE: usize = 32;
pub const ATTR_REQUIRED_LOCUS: usize = 2;
pub const ATTR_MCHUNK_COUNT: usize = 14;
pub const ATTR_LANGUAGE_MASK: usize = 16;
pub const ATTR_MCHUNKS_OFFSET: usize = 24;
pub const ATTR_LABEL_OFFSET: usize = 28;

/// One mchunk attribute entry: location (u64) then size, whose low 48 bits are the bytes.
pub const MCHUNK_ATTR_SIZE: usize = 16;
pub const MCHUNK_SIZE: usize = 8;
pub const MCHUNK_SIZE_MASK: u64 = (1 << 48) - 1;
