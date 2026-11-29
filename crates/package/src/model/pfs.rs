//! Parsed inner-PFS types (pure types; little-endian, parsing and walking live in `formats`).

/// The PFSC header found inside a decrypted PFS image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PfscHeader {
    /// The logical block size (0x10000 on real images).
    pub block_size: i64,
    /// Where the sector map starts, relative to the PFSC header.
    pub block_offsets: i64,
    pub data_start: u64,
    pub data_length: i64,
}

/// One inode record's fields a reader needs (a record is 0xA8 bytes on disk).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PfsInode {
    /// Zero mode ends the inode table; nonzero is a real inode.
    pub mode: u16,
    /// The file size in bytes.
    pub size: i64,
    /// How many PFSC blocks the file spans.
    pub blocks: u32,
    /// The index of the file's first block in the sector map.
    pub loc: u32,
}

/// One dirent of the inner tree, with its full path as the reader reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dirent {
    pub inode: u32,
    /// 2 file, 3 dir, 4 self, 5 parent (`constants::pfs::DIRENT_TYPE_*`).
    pub kind: i32,
    /// The entry's own name, without its directories.
    pub name: String,
}

/// One file of the inner tree, with its full `/`-separated path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PfsFile {
    pub path: String,
    pub inode: u32,
    pub size: i64,
}
