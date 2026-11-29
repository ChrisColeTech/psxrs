//! The CNT header embedded in a PS5 package (docs/02 section 2.10): read positionally at the
//! FIH's CNT offset, big-endian, sharing the PS4 entry-table layout. Only the first 0x64 bytes
//! are required; the table is bounds-checked against the whole file.

use crate::constants::limits;
use crate::constants::magic;
use crate::constants::pkg;
use crate::model::cnt::CntHeader;
use crate::model::error::{Error, Reason};

fn u32_be(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn u64_be(bytes: &[u8], at: usize) -> u64 {
    u64::from_be_bytes([
        bytes[at],
        bytes[at + 1],
        bytes[at + 2],
        bytes[at + 3],
        bytes[at + 4],
        bytes[at + 5],
        bytes[at + 6],
        bytes[at + 7],
    ])
}

fn magic_at(bytes: &[u8]) -> [u8; 4] {
    [bytes[0], bytes[1], bytes[2], bytes[3]]
}

/// Parses the embedded `\x7FCNT` header read at `cnt_offset`. Unlike a PS4 package's own
/// header, no package-size fields are checked (they describe a PS4 layout, not this one).
pub fn parse_embedded_cnt(
    file: &str,
    cnt_offset: u64,
    header: &[u8],
    file_len: u64,
) -> Result<CntHeader, Error> {
    if header.len() < pkg::OFFSET_CONTENT_ID as usize + pkg::CONTENT_ID_SIZE {
        return Err(Error::new(
            file,
            cnt_offset,
            "CNT header",
            Reason::Truncated,
        ));
    }
    let found = magic_at(header);
    if found != magic::TITLE_DATA_MAGIC {
        return Err(Error::new(
            file,
            cnt_offset,
            "CNT magic",
            Reason::BadMagic {
                expected: magic::TITLE_DATA_MAGIC,
                found,
            },
        ));
    }
    let entry_count = u32_be(header, pkg::OFFSET_ENTRY_COUNT as usize);
    if entry_count == 0 || entry_count > limits::MAX_ENTRY_COUNT {
        return Err(Error::new(
            file,
            cnt_offset + pkg::OFFSET_ENTRY_COUNT,
            "entry count",
            Reason::FieldOutOfRange,
        ));
    }
    let table_offset = u32_be(header, pkg::OFFSET_ENTRY_TABLE as usize);
    let table_end = cnt_offset
        + u64::from(table_offset)
        + u64::from(entry_count) * u64::from(limits::ENTRY_SIZE_BYTES);
    if table_end > file_len {
        return Err(Error::new(
            file,
            cnt_offset + pkg::OFFSET_ENTRY_TABLE,
            "entry table",
            Reason::FieldOutOfRange,
        ));
    }
    let mut content_id = [0u8; pkg::CONTENT_ID_SIZE];
    content_id.copy_from_slice(
        &header[pkg::OFFSET_CONTENT_ID as usize
            ..pkg::OFFSET_CONTENT_ID as usize + pkg::CONTENT_ID_SIZE],
    );
    Ok(CntHeader {
        file_count: 0,
        entry_count,
        entry_table_offset: table_offset,
        body_offset: u64_be(header, pkg::OFFSET_BODY as usize),
        body_size: u64_be(header, pkg::OFFSET_BODY_SIZE as usize),
        content_offset: 0,
        content_size: 0,
        content_id,
        content_flags: 0,
        pfs_image_offset: 0,
        pfs_image_size: 0,
        pkg_size: 0,
        pfs_cache_size: 0,
    })
}

/// Whether a `/`-separated name stays inside the directory it is joined to: no empty, `.` or
/// `..` components, no backslashes, drive letters or NULs.
pub fn is_plain_relative_path(path: &str) -> bool {
    !path.contains(['\\', ':']) && has_plain_components(path)
}

/// A non-empty `/`-separated path with no empty, `.` or `..` components and no NULs.
pub fn has_plain_components(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\0')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}
