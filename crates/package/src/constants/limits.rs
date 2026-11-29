//! Sanity limits checked before anything is allocated (the pkg-to-anyps5 safety rules, docs/02 section 2.10:
//! sizes from headers are checked before anything is allocated; every inconsistency is an error).

/// A package's entry-table entry count must stay under this; real packages hold tens of entries.
pub const MAX_ENTRY_COUNT: u32 = 10_000;

/// An entry-table entry is 0x20 bytes; the table itself must start inside the file.
pub const ENTRY_SIZE_BYTES: u32 = 0x20;

/// A single entry's declared size must stay under this; real packages stay far below it.
pub const MAX_ENTRY_SIZE_BYTES: u64 = 256 * 1024 * 1024 * 1024;

/// An inode count the superblock may claim; real trees hold hundreds of inodes.
pub const MAX_INODE_COUNT: u32 = 1_000_000;

/// A PFSC block count the header may claim; the owned dump's tree is in the thousands.
pub const MAX_PFSC_BLOCKS: u64 = 1_000_000;

/// A sector-map entry's block offset must stay under this; a package's image is far smaller.
pub const MAX_PFSC_BLOCK_OFFSET: u64 = 512 * 1024 * 1024 * 1024;

/// A single file's block count must stay under this; real files stay far below it.
pub const MAX_FILE_BLOCKS: u32 = 4_000_000;

/// A decompressed tree block must be exactly this large (a PFS block is 0x10000 bytes).
pub const TREE_BLOCK_SIZE: usize = 0x10000;

/// A dirent name must stay under this; real names are far shorter (the reference bugs, docs/02
/// section 2.12: unbounded inode and dirent loops over a 64 KiB block).
pub const MAX_DIRENT_NAME: usize = 255;

/// A dirent entry must fit inside one decompressed block.
pub const MAX_DIRENT_ENTSIZE: i32 = 0x10000;
