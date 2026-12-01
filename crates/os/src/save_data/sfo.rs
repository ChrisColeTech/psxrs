//! A save directory's `param.sfo` as a table of keys, read and written whole. The container:
//! a 20-byte header (magic, version 1.1, key-table offset, data-table offset, count), 16-byte
//! index entries (key offset u16, format u16, length u32, capacity u32, data offset u32), the
//! NUL-terminated keys in name order, then the values, each padded to four bytes. The index
//! entry size is the one measured on the owner's `param.sfo` (docs/waves/PKG4.md); the three
//! value formats are reference-matched (shadPS4Plus `core/file_format/psf.h`).

use std::collections::BTreeMap;

const MAGIC: [u8; 4] = [0, b'P', b'S', b'F'];
const VERSION: u32 = 0x0101;
const HEADER: usize = 20;
const ENTRY: usize = 16;
const FORMAT_BINARY: u16 = 0x0004;
const FORMAT_TEXT: u16 = 0x0204;
const FORMAT_INTEGER: u16 = 0x0404;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Field {
    /// Text and the bytes its slot holds (the terminator included).
    Text(String, u32),
    Integer(u32),
    Binary(Vec<u8>),
}

pub(crate) type Fields = BTreeMap<String, Field>;

fn padded(length: usize) -> usize {
    length.div_ceil(4) * 4
}

pub(crate) fn encode(fields: &Fields) -> Vec<u8> {
    let mut keys = Vec::new();
    let mut data = Vec::new();
    let mut index = Vec::new();
    for (key, field) in fields {
        let (format, bytes, capacity) = match field {
            Field::Text(text, capacity) => {
                let mut bytes = text.as_bytes().to_vec();
                bytes.truncate((*capacity as usize).saturating_sub(1));
                bytes.push(0);
                (FORMAT_TEXT, bytes, *capacity as usize)
            }
            Field::Integer(value) => (FORMAT_INTEGER, value.to_le_bytes().to_vec(), 4),
            Field::Binary(bytes) => (FORMAT_BINARY, bytes.clone(), bytes.len()),
        };
        index.extend_from_slice(&(keys.len() as u16).to_le_bytes());
        index.extend_from_slice(&format.to_le_bytes());
        index.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        index.extend_from_slice(&(capacity as u32).to_le_bytes());
        index.extend_from_slice(&(data.len() as u32).to_le_bytes());
        keys.extend_from_slice(key.as_bytes());
        keys.push(0);
        let end = data.len() + padded(capacity.max(bytes.len()));
        data.extend_from_slice(&bytes);
        data.resize(end, 0);
    }
    keys.resize(padded(keys.len()), 0);
    let key_table = HEADER + index.len();
    let mut out = Vec::with_capacity(key_table + keys.len() + data.len());
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(key_table as u32).to_le_bytes());
    out.extend_from_slice(&((key_table + keys.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(fields.len() as u32).to_le_bytes());
    out.extend_from_slice(&index);
    out.extend_from_slice(&keys);
    out.extend_from_slice(&data);
    out
}

/// The image's fields, or the first thing wrong with it.
pub(crate) fn decode(bytes: &[u8]) -> Result<Fields, String> {
    let word = |at: usize| -> Result<u32, String> {
        let field = bytes
            .get(at..at + 4)
            .ok_or(format!("truncated at {at:#x}"))?;
        Ok(u32::from_le_bytes([field[0], field[1], field[2], field[3]]))
    };
    if bytes.get(..4) != Some(&MAGIC) {
        return Err("at 0x0: not a param.sfo".to_owned());
    }
    let (key_table, data_table) = (word(8)? as usize, word(12)? as usize);
    let count = word(16)? as usize;
    let mut fields = Fields::new();
    for entry in 0..count {
        let at = HEADER + entry * ENTRY;
        let head = word(at)?;
        let (key_at, format) = (key_table + (head & 0xffff) as usize, (head >> 16) as u16);
        let (length, capacity) = (word(at + 4)? as usize, word(at + 8)?);
        let value_at = data_table + word(at + 12)? as usize;
        let key_bytes = bytes
            .get(key_at..)
            .ok_or(format!("key outside at {at:#x}"))?;
        let key_end = key_bytes.iter().position(|byte| *byte == 0);
        let key = String::from_utf8_lossy(&key_bytes[..key_end.unwrap_or(key_bytes.len())]);
        let value = bytes
            .get(value_at..value_at + length)
            .ok_or(format!("value of {key} outside the image"))?;
        let field = match format {
            FORMAT_TEXT => {
                let end = value.iter().position(|byte| *byte == 0).unwrap_or(length);
                Field::Text(
                    String::from_utf8_lossy(&value[..end]).into_owned(),
                    capacity,
                )
            }
            FORMAT_INTEGER if length == 4 => Field::Integer(word(value_at)?),
            FORMAT_BINARY => Field::Binary(value.to_vec()),
            other => return Err(format!("{key}: format {other:#06x} is not a known one")),
        };
        fields.insert(key.into_owned(), field);
    }
    Ok(fields)
}
