//! Checked little-endian field reads.

use crate::model::Error;

pub fn range<'a>(
    file: &str,
    bytes: &'a [u8],
    offset: u64,
    size: u64,
    field: &str,
) -> Result<&'a [u8], Error> {
    let end = offset
        .checked_add(size)
        .ok_or_else(|| Error::new(file, offset, field, "range arithmetic overflow"))?;
    let start = usize::try_from(offset)
        .map_err(|_| Error::new(file, offset, field, "range does not fit this host"))?;
    let end = usize::try_from(end)
        .map_err(|_| Error::new(file, offset, field, "range does not fit this host"))?;
    bytes
        .get(start..end)
        .ok_or_else(|| Error::new(file, offset, field, "range leaves the file"))
}

pub fn u16(file: &str, bytes: &[u8], at: u64, field: &str) -> Result<u16, Error> {
    let raw = range(file, bytes, at, 2, field)?;
    Ok(u16::from_le_bytes([raw[0], raw[1]]))
}

pub fn u32(file: &str, bytes: &[u8], at: u64, field: &str) -> Result<u32, Error> {
    let raw = range(file, bytes, at, 4, field)?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

pub fn u64(file: &str, bytes: &[u8], at: u64, field: &str) -> Result<u64, Error> {
    let raw = range(file, bytes, at, 8, field)?;
    let mut value = [0u8; 8];
    value.copy_from_slice(raw);
    Ok(u64::from_le_bytes(value))
}

pub fn i64(file: &str, bytes: &[u8], at: u64, field: &str) -> Result<i64, Error> {
    Ok(u64(file, bytes, at, field)? as i64)
}

pub fn c_string(file: &str, table: &[u8], at: u64, field: &str) -> Result<String, Error> {
    let start = usize::try_from(at)
        .map_err(|_| Error::new(file, at, field, "string offset does not fit this host"))?;
    let tail = table
        .get(start..)
        .ok_or_else(|| Error::new(file, at, field, "string offset leaves its table"))?;
    let end = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| Error::new(file, at, field, "string is not terminated"))?;
    std::str::from_utf8(&tail[..end])
        .map(str::to_owned)
        .map_err(|_| Error::new(file, at, field, "string is not UTF-8"))
}
