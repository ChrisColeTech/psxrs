//! Kraken (Oodle newLZ) block constants (docs/02 section 2.10): the block framing a NAPS record
//! selects, the entropy codec ids the stream headers carry, and the canonical Huffman prefix
//! table. Entropy codecs 1, 3 and 5 are not implemented in this build and are refused by name.

/// A Kraken chunk decodes to at most 128 KiB.
pub const CHUNK_MAX: usize = 0x20000;

/// A newLZ chunk that carries a seed starts with this many raw bytes.
pub const SEED_SIZE: usize = 8;

/// Chunk-0 flag: literals are sub-literal (delta) encoded.
pub const CHUNK0_SUB_LIT: u32 = 0x01;

/// Chunk-0 flag: the chunk is newLZ-compressed (not raw entropy arrays).
pub const CHUNK0_NEW_LZ: u32 = 0x02;

/// Chunk-1 flag: literals are sub-literal encoded.
pub const CHUNK1_SUB_LIT: u32 = 0x10;

/// Chunk-1 flag: the chunk is newLZ-compressed.
pub const CHUNK1_NEW_LZ: u32 = 0x20;

/// Chunk-1 flag: the chunk restarts the recent-offset window with a seed.
pub const CHUNK1_RESTART: u32 = 0x40;

/// Entropy codec id: raw bytes (memcpy).
pub const ENTROPY_RAW: u32 = 0;

/// Entropy codec id: tANS — not implemented in this build, refused by name.
pub const ENTROPY_TANS: u32 = 1;

/// Entropy codec id: Huffman, two-way split.
pub const ENTROPY_HUFFMAN2: u32 = 2;

/// Entropy codec id: RLE — not implemented in this build, refused by name.
pub const ENTROPY_RLE: u32 = 3;

/// Entropy codec id: Huffman, four-way split.
pub const ENTROPY_HUFFMAN4: u32 = 4;

/// Entropy codec id: recursive — not implemented in this build, refused by name.
pub const ENTROPY_RECURSIVE: u32 = 5;

/// Maximum nested entropy-array depth accepted from untrusted input.
pub const MAX_RECURSION: usize = 8;

/// Hard bound on package decode workers, independent of untrusted package fields.
pub const MAX_WORKERS: usize = 16;

/// The canonical Huffman LUT indexes 11-bit prefixes.
pub const HUFFMAN_LUT_BITS: u32 = 11;

/// The canonical Huffman LUT has 2048 prefix slots.
pub const HUFFMAN_LUT_SIZE: usize = 1 << HUFFMAN_LUT_BITS;

/// The first prefix slot of each code length 0..=11 in the canonical order.
pub const CODE_PREFIX_ORG: [u32; 12] = [
    0x0, 0x0, 0x2, 0x6, 0xE, 0x1E, 0x3E, 0x7E, 0xFE, 0x1FE, 0x2FE, 0x3FE,
];
