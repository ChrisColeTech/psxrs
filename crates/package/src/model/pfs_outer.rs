//! Parsed outer-layer types of a PS5 package (pure; parsing lives in `formats`).

/// The `\x7FFIH` header's fields a reader needs (little-endian, `constants::fih`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fih {
    pub format_version: u16,
    /// Where the outer PFS segment starts in the package.
    pub pfs_offset: u64,
    pub pfs_size: u64,
    /// Where the outer superblock sits; 0 or outside the segment means the segment start.
    pub superblock_offset: u64,
    /// Where the embedded `\x7FCNT` container starts.
    pub cnt_offset: u64,
}

/// The outer PFS superblock's fields a reader needs (little-endian, `constants::pfs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Superblock {
    pub version: u64,
    pub mode: u16,
    pub block_size: u64,
    pub inode_count: u64,
    pub inode_blocks: u64,
    pub inode_table_block: u64,
    pub seed: [u8; 16],
}

impl Superblock {
    /// Bit 0 of the mode: signed images put a 32-byte hash before every pointer.
    pub fn signed(&self) -> bool {
        self.mode & crate::constants::pfs::MODE_SIGNED != 0
    }

    /// Bit 1 of the mode: block pointers are 64-bit.
    pub fn pointers64(&self) -> bool {
        self.mode & crate::constants::pfs::MODE_64BIT != 0
    }

    /// Bit 2 of the mode: the image is encrypted; readable only with the plain-noauth seed.
    pub fn encrypted(&self) -> bool {
        self.mode & crate::constants::pfs::MODE_ENCRYPTED != 0
    }

    /// How many pointers an indirect block holds at this mode's stride.
    pub fn pointers_per_block(&self, stride: usize) -> usize {
        self.block_size as usize / stride
    }
}

/// One outer inode: its size and its 12 direct plus 5 indirect block pointers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OuterInode {
    pub size: u64,
    pub direct: [u64; crate::constants::pfs::DIRECT_BLOCKS],
    pub indirect: [u64; crate::constants::pfs::INDIRECT_LEVELS],
}

/// A file of the outer PFS resolved to its block list. Reading the bytes is `services` work; this
/// type is the pure result of the inode walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OuterFileMap {
    pub size: u64,
    pub block_size: u64,
    /// The block number of every block of the file, in order.
    pub blocks: Vec<u64>,
}
