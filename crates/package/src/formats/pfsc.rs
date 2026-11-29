//! Pure PFSC parsing and block decompression inside a decrypted PFS image (docs/02 section 2.12):
//! the "PFSC" magic search from 0x20000 in 0x10000 steps, the header fields, the sector map of
//! `num_blocks + 1` little-endian u64 offsets, and the per-block zlib (or stored) decompress.

use flate2::{Decompress, FlushDecompress, Status};

use crate::constants::{limits, magic, pfs};
use crate::model::error::{Error, Reason};
use crate::model::pfs::PfscHeader;

/// Searches the decrypted image for the PFSC magic and returns its offset.
pub fn find(image: &[u8], file: &str) -> Result<u64, Error> {
    let mut at = pfs::PFSC_SEARCH_START;
    while at + 4 <= image.len() as u64 {
        if image[at as usize..at as usize + 4] == magic::PFSC_MAGIC {
            return Ok(at);
        }
        at += pfs::PFSC_SEARCH_STEP;
    }
    Err(Error::new(
        file,
        pfs::PFSC_SEARCH_START,
        "pfs image",
        Reason::NotASource,
    ))
}

/// Parses the PFSC header and the sector map at `pfsc_offset` inside the decrypted image. The map
/// is `num_blocks + 1` little-endian u64 block starts.
pub fn parse(image: &[u8], pfsc_offset: u64, file: &str) -> Result<(PfscHeader, Vec<u64>), Error> {
    let at = pfsc_offset as usize;
    let end = at + pfs::PFSC_HEADER_SIZE as usize;
    if image.len() < end {
        return Err(Error::new(
            file,
            pfsc_offset,
            "pfsc header",
            Reason::Truncated,
        ));
    }
    let header = PfscHeader {
        block_size: i64::from_le_bytes(
            image[at + pfs::PFSC_OFFSET_BLOCK_SIZE as usize
                ..at + pfs::PFSC_OFFSET_BLOCK_SIZE as usize + 8]
                .try_into()
                .map_err(|_| Error::new(file, pfsc_offset, "pfsc block size", Reason::Truncated))?,
        ),
        block_offsets: i64::from_le_bytes(
            image[at + pfs::PFSC_OFFSET_BLOCK_OFFSETS as usize
                ..at + pfs::PFSC_OFFSET_BLOCK_OFFSETS as usize + 8]
                .try_into()
                .map_err(|_| {
                    Error::new(file, pfsc_offset, "pfsc block offsets", Reason::Truncated)
                })?,
        ),
        data_start: u64::from_le_bytes(
            image[at + pfs::PFSC_OFFSET_DATA_START as usize
                ..at + pfs::PFSC_OFFSET_DATA_START as usize + 8]
                .try_into()
                .map_err(|_| Error::new(file, pfsc_offset, "pfsc data start", Reason::Truncated))?,
        ),
        data_length: i64::from_le_bytes(
            image[at + pfs::PFSC_OFFSET_DATA_LENGTH as usize
                ..at + pfs::PFSC_OFFSET_DATA_LENGTH as usize + 8]
                .try_into()
                .map_err(|_| {
                    Error::new(file, pfsc_offset, "pfsc data length", Reason::Truncated)
                })?,
        ),
    };
    check_header(file, pfsc_offset, &header)?;
    let num_blocks = header.data_length as u64 / header.block_size as u64;
    let map = sector_map(
        image,
        pfsc_offset,
        header.block_offsets as u64,
        num_blocks,
        file,
    )?;
    Ok((header, map))
}

fn check_header(file: &str, pfsc_offset: u64, header: &PfscHeader) -> Result<(), Error> {
    if header.block_size <= 0
        || header.block_offsets < 0
        || header.data_length < 0
        || (header.data_length as u64) < header.block_size as u64
    {
        return Err(Error::new(
            file,
            pfsc_offset,
            "pfsc header",
            Reason::FieldOutOfRange,
        ));
    }
    let num_blocks = header.data_length as u64 / header.block_size as u64;
    if num_blocks > limits::MAX_PFSC_BLOCKS {
        return Err(Error::new(
            file,
            pfsc_offset + pfs::PFSC_OFFSET_DATA_LENGTH,
            "pfsc block count",
            Reason::FieldOutOfRange,
        ));
    }
    Ok(())
}

fn sector_map(
    image: &[u8],
    pfsc_offset: u64,
    map_offset: u64,
    num_blocks: u64,
    file: &str,
) -> Result<Vec<u64>, Error> {
    let count = num_blocks + 1;
    let start = pfsc_offset as usize + map_offset as usize;
    let end = start + count as usize * 8;
    if map_offset.checked_mul(8).is_none() || image.len() < end {
        return Err(Error::new(
            file,
            pfsc_offset + map_offset,
            "pfsc sector map",
            Reason::FieldOutOfRange,
        ));
    }
    let mut map = Vec::with_capacity(count as usize);
    for index in 0..count as usize {
        let at = start + index * 8;
        let value = u64::from_le_bytes(image[at..at + 8].try_into().map_err(|_| {
            Error::new(
                file,
                pfsc_offset + map_offset,
                "pfsc sector map",
                Reason::Truncated,
            )
        })?);
        if value > limits::MAX_PFSC_BLOCK_OFFSET {
            return Err(Error::new(
                file,
                pfsc_offset + map_offset + index as u64 * 8,
                "pfsc sector map entry",
                Reason::FieldOutOfRange,
            ));
        }
        map.push(value);
    }
    if map.windows(2).any(|pair| pair[1] < pair[0]) {
        return Err(Error::new(
            file,
            pfsc_offset + map_offset,
            "pfsc sector map",
            Reason::FieldOutOfRange,
        ));
    }
    Ok(map)
}

/// Decompresses one PFSC block into a full 0x10000-byte buffer: `stored.len() == 0x10000` means
/// the block is stored, smaller means zlib. The result must fill exactly one block.
pub fn decompress_block(stored: &[u8], file: &str, offset: u64) -> Result<Vec<u8>, Error> {
    let size = limits::TREE_BLOCK_SIZE;
    let mut out = vec![0u8; size];
    if stored.len() == size {
        out.copy_from_slice(stored);
        return Ok(out);
    }
    let mut inflater = Decompress::new(true);
    match inflater.decompress_vec(stored, &mut out, FlushDecompress::Finish) {
        Ok(Status::StreamEnd) => {}
        Ok(_) => {
            return Err(Error::new(
                file,
                offset,
                "pfsc block",
                Reason::FieldOutOfRange,
            ));
        }
        Err(_) => {
            return Err(Error::new(
                file,
                offset,
                "pfsc block",
                Reason::Unsupported("zlib stream"),
            ));
        }
    }
    if inflater.total_out() as usize != size {
        return Err(Error::new(file, offset, "pfsc block", Reason::Truncated));
    }
    Ok(out)
}
