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

/// The bytes a single file read needs: one 0x10000 block plus one 0x1000 alignment slack.
const READ_RUN: usize = 0x11000;

pub fn read_file(
    handle: &mut File,
    path: &str,
    header: &CntHeader,
    pfsc_offset: u64,
    sector_map: &[u64],
    xts: &Xts,
    inode: &PfsInode,
    field: &str,
) -> Result<Vec<u8>, Error> {
    if inode.blocks == 0 || inode.blocks > limits::MAX_FILE_BLOCKS {
        return Err(Error::new(path, 0, field, Reason::FieldOutOfRange));
    }
    let last = inode.loc as usize + inode.blocks as usize;
    if last >= sector_map.len() {
        return Err(Error::new(path, 0, field, Reason::FieldOutOfRange));
    }
    if inode.size <= (inode.blocks as i64 - 1) * pfs::BLOCK_SIZE as i64 {
        return Err(Error::new(path, 0, field, Reason::FieldOutOfRange));
    }
    let mut out: Vec<u8> = Vec::new();
    for block in 0..inode.blocks as usize {
        let start = sector_map[inode.loc as usize + block];
        let size = sector_map[inode.loc as usize + block + 1] - start;
        if size == 0 || size > pfs::BLOCK_SIZE {
            return Err(Error::new(path, start, field, Reason::FieldOutOfRange));
        }
        append_block(
            handle,
            path,
            header,
            pfsc_offset,
            xts,
            start,
            size,
            &mut out,
            field,
        )?;
    }
    out.truncate(inode.size as usize);
    Ok(out)
}

fn append_block(
    handle: &mut File,
    path: &str,
    header: &CntHeader,
    pfsc_offset: u64,
    xts: &Xts,
    start: u64,
    size: u64,
    out: &mut Vec<u8>,
    field: &str,
) -> Result<(), Error> {
    let into_image = pfsc_offset + start;
    let aligned_back = into_image % pfs::XTS_SECTOR_SIZE;
    let run_at = header.pfs_image_offset + into_image - aligned_back;
    let mut run = vec![0u8; READ_RUN];
    read_at(handle, path, run_at, &mut run, field)?;
    let first_sector = into_image / pfs::XTS_SECTOR_SIZE;
    xts.decrypt_sectors(&mut run, first_sector);
    if aligned_back as usize + size as usize > run.len() {
        return Err(Error::new(path, run_at, field, Reason::Truncated));
    }
    let stored = &run[aligned_back as usize..aligned_back as usize + size as usize];
    let block = pfsc::decompress_block(stored, path, header.pfs_image_offset + into_image)?;
    out.extend_from_slice(&block);
    Ok(())
}
