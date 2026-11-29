//! Pure `\x7FFIH` parsing (docs/02 section 2.10): the finalized-image header of a PS5 package.
//! Little-endian fields; every inconsistency is an error naming the file, the offset and the
//! field. The embedded CNT header is `formats::cnt_embedded`.

use crate::constants::fih;
use crate::constants::magic;
use crate::model::error::{Error, Reason};

fn u16_le(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u64_le(bytes: &[u8], at: usize) -> u64 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&bytes[at..at + 8]);
    u64::from_le_bytes(raw)
}

fn magic_at(bytes: &[u8]) -> [u8; 4] {
    [bytes[0], bytes[1], bytes[2], bytes[3]]
}

/// Parses the first `fih::HEADER_SIZE` bytes of a package file. `file_len` bounds-checks the
/// PFS segment and the CNT offset before anything is read there.
pub fn parse_header(file: &str, header: &[u8], file_len: u64) -> Result<crate::model::Fih, Error> {
    if header.len() < fih::HEADER_SIZE as usize {
        return Err(Error::new(file, 0, "header", Reason::Truncated));
    }
    let found = magic_at(header);
    if found == magic::TITLE_DATA_MAGIC {
        return Err(Error::new(
            file,
            0,
            "magic",
            Reason::Unsupported("a bare CNT package (PS4 style) has no PS5 PFS image"),
        ));
    }
    if found != magic::FIH_MAGIC {
        return Err(Error::new(
            file,
            0,
            "magic",
            Reason::BadMagic {
                expected: magic::FIH_MAGIC,
                found,
            },
        ));
    }
    let signed_byte = header[fih::OFFSET_SIGNED_BYTE as usize];
    if signed_byte == fih::SIGNED_BYTE_RETAIL {
        return Err(Error::new(
            file,
            fih::OFFSET_SIGNED_BYTE,
            "signed byte",
            Reason::Unsupported("retail package: only fake/debug packages are readable"),
        ));
    }
    if signed_byte != fih::SIGNED_BYTE_DEBUG {
        return Err(Error::new(
            file,
            fih::OFFSET_SIGNED_BYTE,
            "signed byte",
            Reason::FieldOutOfRange,
        ));
    }
    let out = crate::model::Fih {
        format_version: u16_le(header, fih::OFFSET_FORMAT_VERSION as usize),
        pfs_offset: u64_le(header, fih::OFFSET_PFS_OFFSET as usize),
        pfs_size: u64_le(header, fih::OFFSET_PFS_SIZE as usize),
        superblock_offset: u64_le(header, fih::OFFSET_SUPERBLOCK as usize),
        cnt_offset: u64_le(header, fih::OFFSET_CNT as usize),
    };
    check_ranges(file, &out, file_len)?;
    Ok(out)
}

/// The PFS segment must fit the file and the CNT offset must leave room for its header.
fn check_ranges(file: &str, header: &crate::model::Fih, file_len: u64) -> Result<(), Error> {
    let pfs_end = header.pfs_offset.saturating_add(header.pfs_size);
    if header.pfs_offset == 0 || header.pfs_size == 0 || pfs_end > file_len {
        return Err(Error::new(
            file,
            fih::OFFSET_PFS_OFFSET,
            "PFS segment",
            Reason::FieldOutOfRange,
        ));
    }
    if header.superblock_offset != 0 && header.superblock_offset >= pfs_end {
        return Err(Error::new(
            file,
            fih::OFFSET_SUPERBLOCK,
            "superblock offset",
            Reason::FieldOutOfRange,
        ));
    }
    if header.cnt_offset.saturating_add(CNT_HEADER_MIN) > file_len {
        return Err(Error::new(
            file,
            fih::OFFSET_CNT,
            "CNT offset",
            Reason::FieldOutOfRange,
        ));
    }
    Ok(())
}

/// The smallest CNT header the embedded reader needs (through the content id).
pub(crate) const CNT_HEADER_MIN: u64 = 0x100;
