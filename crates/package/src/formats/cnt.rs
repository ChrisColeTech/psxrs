//! Pure `\x7FCNT` parsing: the big-endian header, the 32-byte entry-table rows and their bounds
//! (docs/02 sections 2.10 and 2.12). One reader serves both consoles: a PS4 `.pkg` is a bare CNT
//! header and a PS5 package embeds the same header. Every inconsistency is an error.

use crate::constants::limits;
use crate::constants::magic;
use crate::constants::pkg;
use crate::model::cnt::{CntEntry, CntHeader};
use crate::model::error::{Error, Reason};

fn u32_be(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn u64_be(bytes: &[u8], at: usize) -> u64 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&bytes[at..at + 8]);
    u64::from_be_bytes(raw)
}

/// Parses the first 0x1000 bytes of a package file. `file_len` bounds-checks the fields that
/// point into the file.
pub fn parse_header(file: &str, header: &[u8], file_len: u64) -> Result<CntHeader, Error> {
    if header.len() < pkg::OFFSET_PFS_CACHE_SIZE as usize + 4 {
        return Err(Error::new(file, 0, "header", Reason::Truncated));
    }
    if u32_be(header, pkg::OFFSET_MAGIC as usize) != u32::from_be_bytes(magic::TITLE_DATA_MAGIC) {
        let found: [u8; 4] = header[0..4]
            .try_into()
            .map_err(|_| Error::new(file, pkg::OFFSET_MAGIC, "magic", Reason::Truncated))?;
        return Err(Error::new(
            file,
            pkg::OFFSET_MAGIC,
            "magic",
            Reason::BadMagic {
                expected: magic::TITLE_DATA_MAGIC,
                found,
            },
        ));
    }
    let out = CntHeader {
        file_count: u32_be(header, pkg::OFFSET_FILE_COUNT as usize),
        entry_count: u32_be(header, pkg::OFFSET_ENTRY_COUNT as usize),
        entry_table_offset: u32_be(header, pkg::OFFSET_ENTRY_TABLE as usize),
        body_offset: u64_be(header, pkg::OFFSET_BODY as usize),
        body_size: u64_be(header, pkg::OFFSET_BODY_SIZE as usize),
        content_offset: u64_be(header, pkg::OFFSET_CONTENT as usize),
        content_size: u64_be(header, pkg::OFFSET_CONTENT_SIZE as usize),
        content_id: header[pkg::OFFSET_CONTENT_ID as usize
            ..pkg::OFFSET_CONTENT_ID as usize + pkg::CONTENT_ID_SIZE]
            .try_into()
            .map_err(|_| {
                Error::new(
                    file,
                    pkg::OFFSET_CONTENT_ID,
                    "content id",
                    Reason::Truncated,
                )
            })?,
        content_flags: u32_be(header, pkg::OFFSET_CONTENT_FLAGS as usize),
        pfs_image_offset: u64_be(header, pkg::OFFSET_PFS_IMAGE_OFFSET as usize),
        pfs_image_size: u64_be(header, pkg::OFFSET_PFS_IMAGE_SIZE as usize),
        pkg_size: u64_be(header, pkg::OFFSET_PKG_SIZE as usize),
        pfs_cache_size: u32_be(header, pkg::OFFSET_PFS_CACHE_SIZE as usize),
    };
    check_header(file, &out, file_len)?;
    Ok(out)
}

/// The declared sizes must fit the real file before anything is read or allocated.
fn check_header(file: &str, header: &CntHeader, file_len: u64) -> Result<(), Error> {
    if header.entry_count > limits::MAX_ENTRY_COUNT {
        return Err(Error::new(
            file,
            pkg::OFFSET_ENTRY_COUNT,
            "entry count",
            Reason::FieldOutOfRange,
        ));
    }
    let table_end = header.entry_table_offset as u64
        + header.entry_count as u64 * limits::ENTRY_SIZE_BYTES as u64;
    if table_end > file_len {
        return Err(Error::new(
            file,
            pkg::OFFSET_ENTRY_TABLE,
            "entry table",
            Reason::FieldOutOfRange,
        ));
    }
    if header.pkg_size > file_len {
        return Err(Error::new(
            file,
            pkg::OFFSET_PKG_SIZE,
            "pkg size",
            Reason::FieldOutOfRange,
        ));
    }
    let image_end = header
        .pfs_image_offset
        .saturating_add(header.pfs_image_size);
    if image_end > file_len {
        return Err(Error::new(
            file,
            pkg::OFFSET_PFS_IMAGE_OFFSET,
            "pfs image",
            Reason::FieldOutOfRange,
        ));
    }
    Ok(())
}

/// Parses `count` entry-table rows from the raw table bytes.
pub fn parse_entries(
    file: &str,
    table: &[u8],
    count: u32,
    table_offset: u64,
) -> Result<Vec<CntEntry>, Error> {
    let need = count as usize * limits::ENTRY_SIZE_BYTES as usize;
    if table.len() < need {
        return Err(Error::new(
            file,
            table_offset,
            "entry table",
            Reason::Truncated,
        ));
    }
    let mut entries = Vec::with_capacity(count as usize);
    for index in 0..count as usize {
        let at = index * limits::ENTRY_SIZE_BYTES as usize;
        let row: [u8; 32] = table[at..at + 32]
            .try_into()
            .map_err(|_| Error::new(file, table_offset + at as u64, "entry", Reason::Truncated))?;
        entries.push(CntEntry {
            id: u32_be(&row, 0),
            name_offset: u32_be(&row, 4),
            flags1: u32_be(&row, 8),
            flags2: u32_be(&row, 12),
            offset: u32_be(&row, 16),
            size: u32_be(&row, 20),
            padding: u64_be(&row, 24),
        });
    }
    Ok(entries)
}

/// Finds an entry by its well-known id.
pub fn entry_by_id(entries: &[CntEntry], id: u32) -> Option<&CntEntry> {
    entries.iter().find(|entry| entry.id == id)
}
