//! The inner image's metadata tree (docs/02 section 2.10): the tail after the last file holds a
//! superblock whose inode-blocks times block size equals the NAPS mount size exactly, and the
//! flat 0xA8 inode table (mode 0x10 only). The directory walk is `inner::walk`.

use crate::constants::pfs;
use crate::model::error::{Error, Reason};
use crate::model::inner::{InnerInode, InnerTree};

/// The tail search steps in 0x10000 increments.
pub(crate) const TAIL_SEARCH_STEP: u64 = 0x10000;

/// Searches the decoded tail for a superblock covering exactly `mount` bytes. The exact-match
/// rule is what keeps the outer image's superblock from ever being taken for the inner one.
pub fn find_superblock(buf: &[u8], mount: u64) -> Option<usize> {
    let mut at = 0usize;
    while at + 0x40 <= buf.len() {
        let u64_at = |off: usize| -> u64 {
            buf.get(at + off..at + off + 8).map_or(0, |raw| {
                u64::from_le_bytes(raw.try_into().unwrap_or([0u8; 8]))
            })
        };
        let block_size = buf.get(at + 0x20..at + 0x24).map_or(0u64, |raw| {
            u64::from(u32::from_le_bytes(raw.try_into().unwrap_or([0u8; 4])))
        });
        if u64_at(0) == 2
            && u64_at(8) == pfs::SUPERBLOCK_MAGIC
            && u64_at(0x30) > 0
            && u64_at(0x38).wrapping_mul(block_size) == mount
        {
            return Some(at);
        }
        at += TAIL_SEARCH_STEP as usize;
    }
    None
}

/// Parses the tail's superblock and flat inode table. Only the flat mode 0x10 layout is read;
/// anything else is refused by name.
pub fn parse_tree(
    file: &str,
    tail: &[u8],
    superblock_at: usize,
    tail_base: u64,
) -> Result<InnerTree, Error> {
    let sb = &tail[superblock_at..];
    let short = |field: &str| Error::new(file, tail_base, field, Reason::Truncated);
    let u32_at = |off: usize| -> Result<u32, Error> {
        let raw = sb
            .get(off..off + 4)
            .ok_or_else(|| short("superblock field"))?;
        Ok(u32::from_le_bytes(
            raw.try_into().map_err(|_| short("superblock field"))?,
        ))
    };
    let u64_at = |off: usize| -> Result<u64, Error> {
        let raw = sb
            .get(off..off + 8)
            .ok_or_else(|| short("superblock field"))?;
        Ok(u64::from_le_bytes(
            raw.try_into().map_err(|_| short("superblock field"))?,
        ))
    };
    let block_size = u64::from(u32_at(0x20)?);
    let count = u64_at(0x30)?;
    let mode = u16::from_le_bytes(
        sb.get(0x1C..0x1E)
            .ok_or_else(|| short("mode"))?
            .try_into()
            .map_err(|_| short("mode"))?,
    );
    if block_size == 0 || !block_size.is_multiple_of(0x1000) || count == 0 || count > 1_000_000 {
        return Err(Error::new(
            file,
            tail_base,
            "inner superblock",
            Reason::FieldOutOfRange,
        ));
    }
    if mode & 0x13 != pfs::INNER_MODE_FLAT {
        return Err(Error::new(
            file,
            tail_base,
            "inner PFS mode",
            Reason::UnsupportedFeature(format!(
                "inner PFS mode {mode:#x} (only the flat 0x10 layout is known)"
            )),
        ));
    }
    let per_block = block_size as usize / pfs::INNER_INODE_SIZE as usize;
    let table_at = superblock_at + block_size as usize;
    let mut inodes = Vec::with_capacity(count as usize);
    for index in 0..count as usize {
        let at = table_at
            + (index / per_block) * block_size as usize
            + (index % per_block) * pfs::INNER_INODE_SIZE as usize;
        let record = tail
            .get(at..at + pfs::INNER_INODE_SIZE as usize)
            .ok_or_else(|| short("inner inode table"))?;
        let u64_in = |off: usize| -> Result<u64, Error> {
            let raw = record
                .get(off..off + 8)
                .ok_or_else(|| short("inode field"))?;
            Ok(u64::from_le_bytes(
                raw.try_into().map_err(|_| short("inode field"))?,
            ))
        };
        inodes.push(InnerInode {
            mode: u16::from_le_bytes(record[0..2].try_into().map_err(|_| short("inode mode"))?),
            size: u64_in(8)?,
            logical: u64_in(pfs::INNER_INODE_OFFSET_LOGICAL as usize)?,
        });
    }
    Ok(InnerTree {
        block_size,
        inodes,
        tail_base,
    })
}
