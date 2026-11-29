//! PFS and PFSC layout constants for the PS4 fake package (docs/02-PS4-RECOMP-STUDY.md section 2.12).
//! The inner image is little-endian; the outer CNT container is not.

/// XTS sector size: the PFS image decrypts in 0x1000-byte sectors.
pub const XTS_SECTOR_SIZE: u64 = 0x1000;

/// A PFS logical block is 0x10000 bytes.
pub const BLOCK_SIZE: u64 = 0x10000;

/// The decrypted PFS cache length is `pfs_cache_size` times this factor.
pub const CACHE_SIZE_FACTOR: u64 = 2;

/// The "PFSC" magic is searched from this offset in the decrypted image.
pub const PFSC_SEARCH_START: u64 = 0x20000;

/// The search steps in 0x10000 increments until the magic is found.
pub const PFSC_SEARCH_STEP: u64 = 0x10000;

/// The PFSC magic bytes "PFSC" at the start of the PFSC header.
pub const PFSC_MAGIC: [u8; 4] = [0x50, 0x46, 0x53, 0x43];

/// PFSC header: block size s64 at 0x10 (the 0x10000 block size).
pub const PFSC_OFFSET_BLOCK_SIZE: u64 = 0x10;

/// PFSC header: block-offset table position s64 at 0x18.
pub const PFSC_OFFSET_BLOCK_OFFSETS: u64 = 0x18;

/// PFSC header: data start u64 at 0x20.
pub const PFSC_OFFSET_DATA_START: u64 = 0x20;

/// PFSC header: data length s64 at 0x28.
pub const PFSC_OFFSET_DATA_LENGTH: u64 = 0x28;

/// A PFSC header is 0x30 bytes.
pub const PFSC_HEADER_SIZE: u64 = 0x30;

/// The superblock's inode count is a little-endian u32 at 0x30 of block 0.
pub const SUPERBLOCK_OFFSET_NDINODE: u64 = 0x30;

/// An inode record is 0xA8 bytes; the fields used live in the first 104.
pub const INODE_SIZE: u64 = 0xA8;

/// Inode: mode u16 at 0; zero mode ends the table.
pub const INODE_OFFSET_MODE: u64 = 0x0;

/// Inode: size s64 at 8.
pub const INODE_OFFSET_SIZE: u64 = 0x8;

/// Inode: block count u32 at 96.
pub const INODE_OFFSET_BLOCKS: u64 = 96;

/// Inode: location u32 at 100 (an index into the sector map).
pub const INODE_OFFSET_LOC: u64 = 100;

/// The uroot dirent names the image root: "flat_path_table" at 0x10 of a decompressed block.
pub const UROOT_MARKER: &[u8; 15] = b"flat_path_table";

/// The dirent name of the root listing's first entry sits at 0x10; "." starts the name walk.
pub const DIRENT_NAME_OFFSET: u64 = 0x10;

/// ".." sits at 0x28 when a dirent named "." owns offset 0: both mark the walk's start.
pub const DIRENT_NAME_OFFSET_DOTDOT: u64 = 0x28;

/// A dirent is a 16-byte header: ino, type, namelen, entsize, then the name bytes.
pub const DIRENT_HEADER_SIZE: u64 = 16;

/// Dirent: ino s32 at 0; zero ends a listing.
pub const DIRENT_OFFSET_INO: u64 = 0x0;

/// Dirent: type s32 at 4 (2 file, 3 dir, 4 self, 5 parent).
pub const DIRENT_OFFSET_TYPE: u64 = 0x4;

/// Dirent: name length s32 at 8.
pub const DIRENT_OFFSET_NAMELEN: u64 = 0x8;

/// Dirent: entry size s32 at 12.
pub const DIRENT_OFFSET_ENTSIZE: u64 = 0xC;

/// Dirent type: a file.
pub const DIRENT_TYPE_FILE: i32 = 2;

/// Dirent type: a directory.
pub const DIRENT_TYPE_DIR: i32 = 3;

/// Dirent type: the directory itself (".").
pub const DIRENT_TYPE_SELF: i32 = 4;

/// Dirent type: the parent directory ("..").
pub const DIRENT_TYPE_PARENT: i32 = 5;

/// Dirent kind of a file, as the PS5 directory records carry it (u32).
pub const DIRENT_KIND_FILE: u32 = 2;

/// Dirent kind of a directory, as the PS5 directory records carry it (u32).
pub const DIRENT_KIND_DIR: u32 = 3;

/// The seed is 16 bytes at `pfs_image_offset + 0x370` (the PFS superblock's seed field).
pub const SEED_OFFSET_IN_IMAGE: u64 = 0x370;
pub const SEED_SIZE: usize = 16;

// --- The PFS superblock a PS5 package reads (docs/02 section 2.10). Both consoles share the
// --- superblock shape; the PS4 fake package reads the same seed field above. Little-endian.

/// Superblock version u64 at 0x00: 1 or 2.
pub const SUPERBLOCK_OFFSET_VERSION: u64 = 0x00;

/// Superblock magic u64 at 0x08: 20130315 (0x01332A0B).
pub const SUPERBLOCK_OFFSET_MAGIC: u64 = 0x08;

/// The PFS superblock magic value.
pub const SUPERBLOCK_MAGIC: u64 = 20130315;

/// Superblock mode u16 at 0x1C: bit 0 signed, bit 1 64-bit, bit 2 encrypted.
pub const SUPERBLOCK_OFFSET_MODE: u64 = 0x1C;

/// Mode bit: the image is signed; inode pointers carry 32-byte hashes.
pub const MODE_SIGNED: u16 = 0x1;

/// Mode bit: block pointers are 64-bit.
pub const MODE_64BIT: u16 = 0x2;

/// Mode bit: the image is encrypted; only the `PPRPLAIN-NOAUTH!` seed is readable here.
pub const MODE_ENCRYPTED: u16 = 0x4;

/// Superblock block size u32 at 0x20.
pub const SUPERBLOCK_OFFSET_BLOCK_SIZE: u64 = 0x20;

/// Superblock inode count u64 at 0x30.
pub const SUPERBLOCK_OFFSET_INODE_COUNT: u64 = 0x30;

/// Superblock inode-table block count u64 at 0x38 (the inner tail superblock matches the NAPS
/// mount size through this field times the block size).
pub const SUPERBLOCK_OFFSET_INODE_BLOCKS_SIZE: u64 = 0x38;

/// Superblock inode-table block count u64 at 0x40.
pub const SUPERBLOCK_OFFSET_INODE_BLOCKS: u64 = 0x40;

/// Superblock inode-table start block u64 at 0xD8.
pub const SUPERBLOCK_OFFSET_INODE_TABLE_BLOCK: u64 = 0xD8;

/// Superblock seed: 16 bytes at 0x370.
pub const SUPERBLOCK_OFFSET_SEED: u64 = 0x370;

/// A superblock buffer is 0x400 bytes.
pub const SUPERBLOCK_SIZE: usize = 0x400;

/// The seed that marks an unauthenticated PFS: its only readable encrypted mode here.
pub const PLAIN_NOAUTH_SEED: [u8; 16] = *b"PPRPLAIN-NOAUTH!";

/// A PFS block size the superblock may claim; real images use 0x10000.
pub const MAX_BLOCK_SIZE: u64 = 1 << 20;

/// Direct block pointers an inode holds.
pub const DIRECT_BLOCKS: usize = 12;

/// Indirect block pointers an inode holds (triple indirection at most).
pub const INDIRECT_LEVELS: usize = 5;

/// An outer directory is a handful of entries; larger is a corrupt tree.
pub const MAX_OUTER_DIR_SIZE: u64 = 8 << 20;

/// The inner image's flat inode record is 0xA8 bytes.
pub const INNER_INODE_SIZE: u64 = 0xA8;

/// Inner flat inode: the data's logical byte address u64 at 0x60.
pub const INNER_INODE_OFFSET_LOGICAL: u64 = 0x60;

/// The inner superblock's flat mode: 0x10 with no signed/encrypted/64-bit bits.
pub const INNER_MODE_FLAT: u16 = 0x10;

/// The inner metadata (superblock, inodes, directories) after the last file; larger is corrupt.
pub const MAX_INNER_TAIL: u64 = 1 << 30;

/// A directory record may claim at most 0x1000 bytes.
pub const MAX_DIR_RECORD_SIZE: usize = 0x1000;
