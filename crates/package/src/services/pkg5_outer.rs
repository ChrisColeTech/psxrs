//! The open pipeline of a PS5 package, part 2 (docs/02 section 2.10): the outer PFS —
//! superblock, inode table, and the two metadata files the inner image is built over. Part 1
//! (FIH and CNT) lives in `pkg5_open`; the inner image step is in `pkg5`.

use std::fs::File;

use crate::constants::pfs;
use crate::formats::{dir_records, pfs_blocks, pfs_outer};
use crate::model::Fih;
use crate::model::error::{Error, Reason};
use crate::model::pfs_outer::{OuterFileMap, OuterInode, Superblock};
use crate::services::{outer_read, pkg_io};

/// Opens the outer PFS: parses the superblock (the FIH's offset when it sits inside the
/// segment, else the segment start), refuses encrypted images whose seed is not the plain
/// no-auth one, and reads the inode table.
pub fn open_outer(
    handle: &mut File,
    name: &str,
    fih_header: &Fih,
) -> Result<(Superblock, Vec<OuterInode>), Error> {
    let in_segment = fih_header.superblock_offset >= fih_header.pfs_offset
        && fih_header
            .superblock_offset
            .saturating_add(pfs::SUPERBLOCK_SIZE as u64)
            <= fih_header.pfs_offset.saturating_add(fih_header.pfs_size);
    let superblock_at = if in_segment {
        fih_header.superblock_offset
    } else {
        fih_header.pfs_offset
    };
    let bytes = pkg_io::read_vec(
        handle,
        name,
        superblock_at,
        pfs::SUPERBLOCK_SIZE,
        "outer superblock",
    )?;
    let superblock = pfs_outer::parse_superblock(name, &bytes, superblock_at)?;
    if superblock.encrypted() && superblock.seed != pfs::PLAIN_NOAUTH_SEED {
        return Err(Error::new(
            name,
            superblock_at + pfs::SUPERBLOCK_OFFSET_SEED,
            "outer PFS",
            Reason::Unsupported(
                "encrypted outer PFS (its seed is not PPRPLAIN-NOAUTH!); a key is needed",
            ),
        ));
    }
    let layout = pfs_outer::inode_layout(&superblock);
    let table_len = superblock
        .inode_blocks
        .checked_mul(superblock.block_size)
        .filter(|&len| len <= fih_header.pfs_size)
        .ok_or_else(|| {
            Error::new(
                name,
                superblock_at + pfs::SUPERBLOCK_OFFSET_INODE_BLOCKS,
                "inode table",
                Reason::FieldOutOfRange,
            )
        })?;
    let table_at = fih_header
        .pfs_offset
        .saturating_add(superblock.inode_table_block * superblock.block_size);
    let table = pkg_io::read_vec(handle, name, table_at, table_len as usize, "inode table")?;
    let inodes = pfs_outer::parse_inode_table(name, &table, table_at, &superblock, &layout)?;
    Ok((superblock, inodes))
}

/// Finds a regular file by name anywhere in the outer tree and resolves its block map.
pub fn find_outer_file(
    handle: &mut File,
    name: &str,
    fih_header: &Fih,
    superblock: &Superblock,
    inodes: &[OuterInode],
    target: &str,
) -> Result<Option<OuterFileMap>, Error> {
    let layout = pfs_outer::inode_layout(superblock);
    let mut stack = vec![0u32];
    let mut seen = vec![false; inodes.len()];
    while let Some(dir) = stack.pop() {
        let Some(inode) = inodes.get(dir as usize).copied() else {
            continue;
        };
        if seen[dir as usize] {
            continue;
        }
        seen[dir as usize] = true;
        if inode.size > pfs::MAX_OUTER_DIR_SIZE {
            return Err(Error::new(
                name,
                inode.size,
                "outer directory",
                Reason::FieldOutOfRange,
            ));
        }
        let map = resolve_file(
            handle,
            name,
            fih_header.pfs_offset,
            fih_header.pfs_size,
            superblock,
            &layout,
            inodes,
            dir,
        )?;
        let mut bytes = vec![0u8; map.size as usize];
        outer_read::read_outer(handle, name, fih_header.pfs_offset, &map, 0, &mut bytes)?;
        for record in dir_records::read_dir(name, 0, &bytes, superblock.block_size as usize)? {
            if record.name == b"." || record.name == b".." || record.ino as usize >= inodes.len() {
                continue;
            }
            match record.kind {
                pfs::DIRENT_KIND_DIR => stack.push(record.ino),
                kind if kind == pfs::DIRENT_TYPE_FILE as u32
                    && record.name == target.as_bytes() =>
                {
                    return Ok(Some(resolve_file(
                        handle,
                        name,
                        fih_header.pfs_offset,
                        fih_header.pfs_size,
                        superblock,
                        &layout,
                        inodes,
                        record.ino,
                    )?));
                }
                _ => {}
            }
        }
    }
    Ok(None)
}

/// Resolves one outer inode to its file's block map, reading indirect blocks as needed. The
/// file's size must stay inside the PFS segment before anything is listed.
#[allow(clippy::too_many_arguments)]
pub fn resolve_file(
    handle: &mut File,
    name: &str,
    base: u64,
    segment_size: u64,
    superblock: &Superblock,
    layout: &pfs_outer::InodeLayout,
    inodes: &[OuterInode],
    ino: u32,
) -> Result<OuterFileMap, Error> {
    let inode = inodes
        .get(ino as usize)
        .ok_or_else(|| Error::new(name, 0, "outer inode", Reason::FieldOutOfRange))?;
    if inode.size > segment_size {
        return Err(Error::new(
            name,
            inode.size,
            "outer file size",
            Reason::FieldOutOfRange,
        ));
    }
    let count = inode.size.div_ceil(superblock.block_size);
    let block_size = superblock.block_size;
    let mut read_block = |block: u64| -> Result<Vec<u8>, Error> {
        pkg_io::read_vec(
            handle,
            name,
            base + block * block_size,
            block_size as usize,
            "outer block",
        )
    };
    let blocks = pfs_blocks::block_list(name, superblock, layout, inode, count, &mut read_block)?;
    Ok(OuterFileMap {
        size: inode.size,
        block_size,
        blocks,
    })
}
