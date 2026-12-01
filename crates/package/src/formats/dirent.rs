//! Raw dirent records of the inner PFS (docs/02 section 2.12): the 16-byte header (ino, type,
//! namelen, entsize) and the name bytes, read and bounds-checked from a decompressed block. A
//! terminator dirent has inode 0; a listing ends at it.

use crate::constants::limits;
use crate::constants::pfs;
use crate::model::error::{Error, Reason};

/// One dirent read from a decompressed block.
pub struct RawDirent {
    pub inode: u32,
    /// 2 file, 3 dir, 4 self, 5 parent (`constants::pfs::DIRENT_TYPE_*`).
    pub kind: i32,
    pub name: String,
    /// The entry's stride in bytes; the walk advances by it.
    pub entsize: usize,
}

fn le32(bytes: &[u8]) -> i32 {
    let mut raw = [0u8; 4];
    raw.copy_from_slice(bytes);
    i32::from_le_bytes(raw)
}

/// Whether `block`'s entries end at byte `at` because no header fits after it: an entry never
/// crosses a block, so a full block has no terminator. The bytes left over must be zero.
pub fn at_block_end(block: &[u8], at: usize, file: &str) -> Result<bool, Error> {
    let left = block
        .get(at..)
        .ok_or_else(|| Error::new(file, at as u64, "dirent", Reason::Truncated))?;
    if left.len() >= pfs::DIRENT_HEADER_SIZE as usize {
        return Ok(false);
    }
    if left.iter().any(|&byte| byte != 0) {
        return Err(Error::new(file, at as u64, "dirent", Reason::Truncated));
    }
    Ok(true)
}

/// Reads the dirent at byte `at` of `block`. The header must fit the block; a named dirent's
/// name and entry size must sit inside it too. Every inconsistency is an error.
pub fn read(block: &[u8], at: usize, file: &str) -> Result<RawDirent, Error> {
    let header = pfs::DIRENT_HEADER_SIZE as usize;
    if at + header > block.len() {
        return Err(Error::new(file, at as u64, "dirent", Reason::Truncated));
    }
    let inode = le32(&block[at + pfs::DIRENT_OFFSET_INO as usize..at + 4]);
    let kind = le32(&block[at + pfs::DIRENT_OFFSET_TYPE as usize..at + 8]);
    if inode == 0 {
        return Ok(RawDirent {
            inode: 0,
            kind,
            name: String::new(),
            entsize: 0,
        });
    }
    let namelen = le32(&block[at + pfs::DIRENT_OFFSET_NAMELEN as usize..at + 12]);
    let entsize = le32(&block[at + pfs::DIRENT_OFFSET_ENTSIZE as usize..at + 16]);
    let named = header + namelen.max(0) as usize;
    if namelen <= 0 || namelen as usize > limits::MAX_DIRENT_NAME || at + named > block.len() {
        return Err(Error::new(
            file,
            at as u64,
            "dirent name",
            Reason::FieldOutOfRange,
        ));
    }
    if entsize < named as i32
        || entsize > limits::MAX_DIRENT_ENTSIZE
        || entsize as usize > block.len() - at
    {
        return Err(Error::new(
            file,
            at as u64,
            "dirent size",
            Reason::FieldOutOfRange,
        ));
    }
    let from = at + header;
    Ok(RawDirent {
        inode: u32::try_from(inode)
            .map_err(|_| Error::new(file, at as u64, "dirent ino", Reason::FieldOutOfRange))?,
        kind,
        name: String::from_utf8_lossy(&block[from..from + namelen as usize]).into_owned(),
        entsize: entsize as usize,
    })
}
