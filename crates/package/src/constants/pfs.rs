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

/// The seed is 16 bytes at `pfs_image_offset + 0x370` (the PFS superblock's seed field).
pub const SEED_OFFSET_IN_IMAGE: u64 = 0x370;
pub const SEED_SIZE: usize = 16;
