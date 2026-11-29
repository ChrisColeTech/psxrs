//! `naps_pkg_layout.dat` layout constants (docs/02 section 2.10): the strides of its packed
//! tables and the block sizes its counts refer to. All offsets are little-endian.

/// The inner image's logical block size: a Kraken or stored block decodes to this many bytes.
pub const UBLOCK_SIZE: u64 = 0x40000;

/// The outer block size the header counts `pfs_image.dat` in.
pub const OUTER_BLOCK_SIZE: u64 = 0x10000;

/// The packed 16-byte header carries all six counts.
pub const HEADER_SIZE: usize = 16;

/// One outer-block digest: 8 bytes.
pub const OUTER_DIGEST_STRIDE: usize = 8;

/// One shuffle pattern: 8 bytes.
pub const SHUFFLE_STRIDE: usize = 8;

/// One file-offset record: a 5-byte little-endian offset plus a kind byte.
pub const FILE_OFFSET_STRIDE: usize = 6;

/// One u2c record: 10 bytes.
pub const U2C_STRIDE: usize = 10;

/// One CblockInfo record: 9 bytes.
pub const CBLOCK_STRIDE: usize = 9;

/// File-offset kind of the terminal mount-size entry; inside the image it opens a sparse region.
pub const KIND_MOUNT: u8 = 0x40;

/// `naps_pkg_layout.dat` reaches tens of MiB on real packages (outer digests dominate); larger
/// is a corrupt layout.
pub const MAX_LAYOUT_SIZE: u64 = 1 << 30;
