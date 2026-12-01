//! Pure `param.sfo` (PSF) parsing: the little-endian index of key-value pairs. The index entries
//! are 16 bytes (key offset u16, type u16, value length u32, value max length u32, value offset
//! u32) — measured on the owner's real `param.sfo` (docs/waves/PKG4.md, verification runs). The
//! reader pulls TITLE, TITLE_ID and APP_VER for the probe.

use crate::constants::magic;
use crate::model::error::{Error, Reason};

/// The fields the probe reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sfo {
    pub title: String,
    pub title_id: String,
    pub app_ver: String,
    pub content_id: String,
    /// CATEGORY: what the package is (an application, a patch, ...); empty when absent.
    pub category: String,
}

const INDEX_OFFSET: usize = 0x14;
const ENTRY_SIZE: usize = 16;
const TYPE_UTF8: u16 = 0x0204;
const TYPE_UTF8_SPECIAL: u16 = 0x0404;
/// A 32-bit integer entry: format `0x0404` with a length of four bytes (shadPS4Plus
/// `core/file_format/psf.h` `PSFEntryFmt::Integer`). `parse` above also accepts this code for
/// its string keys, which no integer entry carries.
const TYPE_INT32: u16 = 0x0404;

fn u32_le(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn u16_le(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

/// Parses a `param.sfo` image. `base` is the entry's offset inside the package, for error naming.
pub fn parse(file: &str, base: u64, data: &[u8]) -> Result<Sfo, Error> {
    if data.len() < INDEX_OFFSET + ENTRY_SIZE {
        return Err(Error::new(
            file,
            base,
            "param.sfo header",
            Reason::Truncated,
        ));
    }
    if data[0..4] != magic::PSF_MAGIC {
        let found: [u8; 4] = data[0..4]
            .try_into()
            .map_err(|_| Error::new(file, base, "param.sfo magic", Reason::Truncated))?;
        return Err(Error::new(
            file,
            base,
            "param.sfo magic",
            Reason::BadMagic {
                expected: magic::PSF_MAGIC,
                found,
            },
        ));
    }
    let key_table = u32_le(data, 8) as usize;
    let data_table = u32_le(data, 12) as usize;
    if data_table < INDEX_OFFSET
        || key_table < INDEX_OFFSET
        || data_table > data.len()
        || key_table > data.len()
    {
        return Err(Error::new(
            file,
            base + 8,
            "param.sfo tables",
            Reason::FieldOutOfRange,
        ));
    }
    // The index ends where the first table starts; either table order is accepted.
    let index_end = key_table.min(data_table);
    let count = (index_end - INDEX_OFFSET) / ENTRY_SIZE;

    let mut out = Sfo {
        title: String::new(),
        title_id: String::new(),
        app_ver: String::new(),
        content_id: String::new(),
        category: String::new(),
    };
    for index in 0..count {
        let at = INDEX_OFFSET + index * ENTRY_SIZE;
        let key_offset = u16_le(data, at) as usize;
        let kind = u16_le(data, at + 2);
        let data_offset = u32_le(data, at + 12) as usize;
        let key_at = key_table + key_offset;
        let key = read_string(data, key_at, file, base + key_at as u64, "param.sfo key")?;
        if kind == TYPE_UTF8 || kind == TYPE_UTF8_SPECIAL {
            let value_at = data_table + data_offset;
            let value = read_string(
                data,
                value_at,
                file,
                base + value_at as u64,
                "param.sfo value",
            )?;
            match key.as_str() {
                "TITLE" => out.title = value,
                "TITLE_ID" => out.title_id = value,
                "APP_VER" => out.app_ver = value,
                "CONTENT_ID" => out.content_id = value,
                "CATEGORY" => out.category = value,
                _ => {}
            }
        }
    }
    finish(out, file, base)
}

/// The value of the 32-bit integer entry `key` (index type `0x0404`, four bytes), or `None` when
/// the image has no such entry. The image is validated as `parse` validates it.
pub fn integer(file: &str, base: u64, data: &[u8], key: &str) -> Result<Option<u32>, Error> {
    parse(file, base, data)?;
    let (key_table, data_table) = (u32_le(data, 8) as usize, u32_le(data, 12) as usize);
    let count = (key_table.min(data_table) - INDEX_OFFSET) / ENTRY_SIZE;
    for index in 0..count {
        let at = INDEX_OFFSET + index * ENTRY_SIZE;
        let key_at = key_table + u16_le(data, at) as usize;
        let name = read_string(data, key_at, file, base + key_at as u64, "param.sfo key")?;
        if name != key || u16_le(data, at + 2) != TYPE_INT32 || u32_le(data, at + 4) != 4 {
            continue;
        }
        let value_at = data_table + u32_le(data, at + 12) as usize;
        let bytes = data
            .get(value_at..value_at + 4)
            .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
            .ok_or_else(|| Error::new(file, base + value_at as u64, key, Reason::Truncated))?;
        return Ok(Some(u32::from_le_bytes(bytes)));
    }
    Ok(None)
}

/// A missing TITLE or TITLE_ID is an inconsistency, not a default.
fn finish(out: Sfo, file: &str, base: u64) -> Result<Sfo, Error> {
    if out.title.is_empty() {
        return Err(Error::new(
            file,
            base,
            "param.sfo TITLE",
            Reason::NotASource,
        ));
    }
    if out.title_id.is_empty() {
        return Err(Error::new(
            file,
            base,
            "param.sfo TITLE_ID",
            Reason::NotASource,
        ));
    }
    Ok(out)
}

fn read_string(
    data: &[u8],
    at: usize,
    file: &str,
    offset: u64,
    field: &str,
) -> Result<String, Error> {
    if at >= data.len() {
        return Err(Error::new(file, offset, field, Reason::Truncated));
    }
    let end = data[at..]
        .iter()
        .position(|b| *b == 0)
        .map(|p| at + p)
        .ok_or_else(|| Error::new(file, offset, field, Reason::Truncated))?;
    Ok(String::from_utf8_lossy(&data[at..end]).into_owned())
}
