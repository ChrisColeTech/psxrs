//! Parsed inner-image types of a PS5 package (pure; walking lives in `formats::inner`).

/// One flat inode of the inner superblock's table (mode 0x10: mode, size, logical address).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InnerInode {
    pub mode: u16,
    pub size: u64,
    pub logical: u64,
}

impl InnerInode {
    /// The mode's directory bit (0x4000 of the mode word).
    pub fn is_dir(&self) -> bool {
        self.mode & 0xF000 == 0x4000
    }
}

/// One file of the inner image, listed under uroot with its `/`-separated path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InnerFile {
    pub path: String,
    /// The file's logical byte address in the image.
    pub logical: u64,
    pub size: u64,
}

/// The inner superblock's fields plus its inode table, all found in the decoded tail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InnerTree {
    pub block_size: u64,
    pub inodes: Vec<InnerInode>,
    /// The logical address the tail was decoded from.
    pub tail_base: u64,
}
