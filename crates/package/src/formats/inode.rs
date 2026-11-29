//! Raw inode records of the inner PFS (docs/02 section 2.12): the superblock's claimed inode
//! count, and the 0xA8-byte records read from the table blocks until a zero mode ends the table.
//! Only the first 104 bytes of each record carry fields a reader needs.

use crate::constants::limits;
use crate::constants::pfs;
use crate::model::error::{Error, Reason};
use crate::model::pfs::PfsInode;

fn le64(bytes: &[u8]) -> i64 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(bytes);
    i64::from_le_bytes(raw)
}

fn le_u32(bytes: &[u8]) -> u32 {
    let mut raw = [0u8; 4];
    raw.copy_from_slice(bytes);
    u32::from_le_bytes(raw)
}

/// The superblock's inode count: a little-endian u32 at 0x30 of block 0, nonzero and bounded.
pub fn superblock_ndinode(block: &[u8], file: &str) -> Result<u64, Error> {
    let at = pfs::SUPERBLOCK_OFFSET_NDINODE as usize;
    let raw = le_u32(&block[at..at + 4]) as u64;
    if raw == 0 || raw > limits::MAX_INODE_COUNT as u64 {
        return Err(Error::new(
            file,
            pfs::SUPERBLOCK_OFFSET_NDINODE,
            "ndinode",
            Reason::FieldOutOfRange,
        ));
    }
    Ok(raw)
}

/// How many blocks the inode table spans: the records rounded up to whole 0x10000 blocks.
pub fn occupied_blocks(ndinode: u64) -> u64 {
    (ndinode * pfs::INODE_SIZE).div_ceil(pfs::BLOCK_SIZE)
}

/// Reads one block's inode records into `into`, stopping at a zero mode, the claimed count, or
/// the end of the block (the reference bug docs/02 §2.12 records: unbounded inode loops).
pub fn scan(block: &[u8], into: &mut Vec<PfsInode>, claimed: usize) {
    let stride = pfs::INODE_SIZE as usize;
    let mut at = 0usize;
    while at + stride <= block.len() && into.len() < claimed {
        let mode = u16::from_le_bytes([block[at], block[at + 1]]);
        if mode == 0 {
            break;
        }
        into.push(PfsInode {
            mode,
            size: le64(&block[at + pfs::INODE_OFFSET_SIZE as usize..at + 16]),
            blocks: le_u32(&block[at + pfs::INODE_OFFSET_BLOCKS as usize..at + 100]),
            loc: le_u32(&block[at + pfs::INODE_OFFSET_LOC as usize..at + 104]),
        });
        at += stride;
    }
}
