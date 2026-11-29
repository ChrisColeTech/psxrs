//! Pure outer-PFS parsing (docs/02 section 2.10): the superblock, the four inode layouts, the
//! inode table and the block lists (12 direct slots, up to triple indirect). Block reads reach
//! the caller through a closure, so this layer stays pure.

use crate::constants::pfs;
use crate::model::error::{Error, Reason};
use crate::model::pfs_outer::{OuterInode, Superblock};

fn u64_at(buf: &[u8], at: usize, file: &str, offset: u64, field: &str) -> Result<u64, Error> {
    let raw = buf
        .get(at..at + 8)
        .ok_or_else(|| Error::new(file, offset, field, Reason::Truncated))?;
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(raw);
    Ok(u64::from_le_bytes(bytes))
}

/// Where block pointers sit in an inode record at this mode: signed images put a 32-byte hash
/// before every pointer, and 64-bit images widen each pointer.
#[derive(Clone, Copy, Debug)]
pub struct InodeLayout {
    pub record_size: usize,
    pub first_ptr: usize,
    pub stride: usize,
    pub hash_size: usize,
    pub ptr64: bool,
}

impl InodeLayout {
    /// The pointer `index` at `base`: inode records base at `first_ptr` (after the size and
    /// mode fields), indirect blocks at 0. Signed images put a 32-byte hash before each.
    pub(crate) fn pointer(
        &self,
        buf: &[u8],
        base: usize,
        index: usize,
        file: &str,
        at: u64,
    ) -> Result<u64, Error> {
        let start = base + index * self.stride + self.hash_size;
        let width = if self.ptr64 { 8 } else { 4 };
        let raw = buf
            .get(start..start + width)
            .ok_or_else(|| Error::new(file, at, "inode pointer", Reason::Truncated))?;
        if self.ptr64 {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(raw);
            Ok(u64::from_le_bytes(bytes))
        } else {
            let mut bytes = [0u8; 4];
            bytes.copy_from_slice(raw);
            Ok(u64::from(u32::from_le_bytes(bytes)))
        }
    }
}

/// Parses a 0x400-byte superblock: version 1 or 2, the PFS magic, plausible sizes, and the seed.
pub fn parse_superblock(file: &str, buf: &[u8], at: u64) -> Result<Superblock, Error> {
    if buf.len() < pfs::SUPERBLOCK_SIZE {
        return Err(Error::new(file, at, "superblock", Reason::Truncated));
    }
    let version = u64_at(buf, 0, file, at, "version")?;
    let magic = u64_at(buf, 8, file, at, "magic")?;
    if magic != pfs::SUPERBLOCK_MAGIC || !(version == 1 || version == 2) {
        return Err(Error::new(
            file,
            at,
            "superblock magic",
            Reason::BadMagic64 {
                expected: pfs::SUPERBLOCK_MAGIC,
                found: magic,
            },
        ));
    }
    let mut block_bytes = [0u8; 4];
    block_bytes.copy_from_slice(&buf[pfs::SUPERBLOCK_OFFSET_BLOCK_SIZE as usize..][..4]);
    let block_size = u64::from(u32::from_le_bytes(block_bytes));
    if block_size == 0 || block_size > pfs::MAX_BLOCK_SIZE || !block_size.is_multiple_of(0x1000) {
        return Err(Error::new(
            file,
            at + pfs::SUPERBLOCK_OFFSET_BLOCK_SIZE,
            "block size",
            Reason::FieldOutOfRange,
        ));
    }
    let inode_count = u64_at(
        buf,
        pfs::SUPERBLOCK_OFFSET_INODE_COUNT as usize,
        file,
        at,
        "inode count",
    )?;
    if inode_count == 0 || inode_count > 1 << 20 {
        return Err(Error::new(
            file,
            at + pfs::SUPERBLOCK_OFFSET_INODE_COUNT,
            "inode count",
            Reason::FieldOutOfRange,
        ));
    }
    let mut seed = [0u8; pfs::SEED_SIZE];
    let seed_at = pfs::SUPERBLOCK_OFFSET_SEED as usize;
    seed.copy_from_slice(&buf[seed_at..seed_at + pfs::SEED_SIZE]);
    Ok(Superblock {
        version,
        mode: u16::from_le_bytes(buf[0x1C..0x1E].try_into().map_err(|_| {
            Error::new(
                file,
                at + pfs::SUPERBLOCK_OFFSET_MODE,
                "mode",
                Reason::Truncated,
            )
        })?),
        block_size,
        inode_count,
        inode_blocks: u64_at(
            buf,
            pfs::SUPERBLOCK_OFFSET_INODE_BLOCKS as usize,
            file,
            at,
            "inode blocks",
        )?
        .max(1),
        inode_table_block: u64_at(
            buf,
            pfs::SUPERBLOCK_OFFSET_INODE_TABLE_BLOCK as usize,
            file,
            at,
            "inode table block",
        )?,
        seed,
    })
}

/// The inode layout the superblock's mode selects.
pub fn inode_layout(superblock: &Superblock) -> InodeLayout {
    let (record_size, first_ptr, stride, hash_size, ptr64) =
        match (superblock.signed(), superblock.pointers64()) {
            (true, false) => (0x2C8, 0x64, 36, 32, false),
            (true, true) => (0x310, 0x68, 40, 32, true),
            (false, false) => (0xA8, 0x64, 4, 0, false),
            (false, true) => (0x100, 0x68, 8, 0, true),
        };
    InodeLayout {
        record_size,
        first_ptr,
        stride,
        hash_size,
        ptr64,
    }
}

/// Parses the inode table: `count` records laid out `per_block` to a block inside `table`.
pub fn parse_inode_table(
    file: &str,
    table: &[u8],
    table_at: u64,
    superblock: &Superblock,
    layout: &InodeLayout,
) -> Result<Vec<OuterInode>, Error> {
    let per_block = superblock.block_size as usize / layout.record_size;
    let count = superblock.inode_count as usize;
    let mut inodes = Vec::new();
    for index in 0..count {
        let at = (index / per_block) * superblock.block_size as usize
            + (index % per_block) * layout.record_size;
        let record = table
            .get(at..at + layout.record_size)
            .ok_or_else(|| Error::new(file, table_at + at as u64, "inode", Reason::Truncated))?;
        let size = u64_at(record, 8, file, table_at + at as u64, "inode size")?;
        let mut direct = [0u64; pfs::DIRECT_BLOCKS];
        for (slot_index, slot) in direct.iter_mut().enumerate() {
            *slot = layout.pointer(
                record,
                layout.first_ptr,
                slot_index,
                file,
                table_at + at as u64,
            )?;
        }
        let mut indirect = [0u64; pfs::INDIRECT_LEVELS];
        for (slot_index, slot) in indirect.iter_mut().enumerate() {
            *slot = layout.pointer(
                record,
                layout.first_ptr,
                pfs::DIRECT_BLOCKS + slot_index,
                file,
                table_at + at as u64,
            )?;
        }
        inodes.push(OuterInode {
            size,
            direct,
            indirect,
        });
    }
    Ok(inodes)
}
