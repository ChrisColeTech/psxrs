//! Reads one inner-PFS file's bytes out of the package (docs/02 section 2.12, step h): the
//! inode's `loc` indexes the sector map; each block's bytes are read from the package aligned
//! back to a 0x1000 boundary, XTS-decrypted as whole sectors, sliced, and zlib-inflated when the
//! block was stored compressed. The last block is truncated to the inode's size.

use std::fs::File;

use crate::constants::limits;
use crate::constants::pfs;
use crate::crypto::xts::Xts;
use crate::formats::pfsc;
use crate::model::cnt::CntHeader;
use crate::model::error::{Error, Reason};
use crate::model::pfs::PfsInode;
use crate::services::pkg_io::read_at;

/// Everything a read needs besides the file handle: the header's PFS positions, the sector map
/// and the XTS context.
pub struct Source<'a> {
    pub header: &'a CntHeader,
    pub pfsc_offset: u64,
    pub sector_map: &'a [u64],
    pub xts: &'a Xts,
}

pub fn read_file(
    handle: &mut File,
    path: &str,
    source: &Source<'_>,
    inode: &PfsInode,
    field: &str,
) -> Result<Vec<u8>, Error> {
    check(path, source, inode, field)?;
    let mut out: Vec<u8> = Vec::new();
    if inode.size == 0 {
        return Ok(out);
    }
    for block in 0..u64::from(inode.blocks) {
        out.extend_from_slice(&read_block(handle, path, source, inode, block, field)?);
    }
    out.truncate(inode.size as usize);
    Ok(out)
}

/// The inode's block run lies inside the sector map, and its size needs every block and no more.
/// An empty file still has one block.
pub fn check(path: &str, source: &Source<'_>, inode: &PfsInode, field: &str) -> Result<(), Error> {
    if inode.blocks == 0 || inode.blocks > limits::MAX_FILE_BLOCKS {
        return Err(Error::new(path, 0, field, Reason::FieldOutOfRange));
    }
    let last = inode.loc as usize + inode.blocks as usize;
    if last >= source.sector_map.len() {
        return Err(Error::new(path, 0, field, Reason::FieldOutOfRange));
    }
    let blocks = u64::try_from(inode.size)
        .map_err(|_| Error::new(path, 0, field, Reason::FieldOutOfRange))?
        .div_ceil(pfs::BLOCK_SIZE)
        .max(1);
    if blocks != u64::from(inode.blocks) {
        return Err(Error::new(path, 0, field, Reason::FieldOutOfRange));
    }
    Ok(())
}

/// One whole decoded block of a checked inode's file, by its index in the file.
pub fn read_block(
    handle: &mut File,
    path: &str,
    source: &Source<'_>,
    inode: &PfsInode,
    block: u64,
    field: &str,
) -> Result<Vec<u8>, Error> {
    if block >= u64::from(inode.blocks) {
        return Err(Error::new(path, block, field, Reason::FieldOutOfRange));
    }
    let at = inode.loc as usize + block as usize;
    let bounds = source.sector_map.get(at).zip(source.sector_map.get(at + 1));
    let (start, end) =
        bounds.ok_or_else(|| Error::new(path, block, field, Reason::FieldOutOfRange))?;
    let size = end.saturating_sub(*start);
    if size == 0 || size > pfs::BLOCK_SIZE {
        return Err(Error::new(path, *start, field, Reason::FieldOutOfRange));
    }
    decode_block(handle, path, source, *start, size, field)
}

fn decode_block(
    handle: &mut File,
    path: &str,
    source: &Source<'_>,
    start: u64,
    size: u64,
    field: &str,
) -> Result<Vec<u8>, Error> {
    let into_image = source.pfsc_offset + start;
    let aligned_back = into_image % pfs::XTS_SECTOR_SIZE;
    let run_at = source.header.pfs_image_offset + into_image - aligned_back;
    // Only the sectors that hold the block: nothing need follow the package's last one.
    let sectors = (aligned_back + size).next_multiple_of(pfs::XTS_SECTOR_SIZE);
    let mut run = vec![0u8; sectors as usize];
    read_at(handle, path, run_at, &mut run, field)?;
    source
        .xts
        .decrypt_sectors(&mut run, into_image / pfs::XTS_SECTOR_SIZE);
    let from = aligned_back as usize;
    let stored = &run[from..from + size as usize];
    pfsc::decompress_block(stored, path, source.header.pfs_image_offset + into_image)
}
