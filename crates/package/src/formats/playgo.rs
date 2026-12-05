//! Pure `sce_sys/playgo-chunk.dat` parsing: each chunk's required locus, language mask, label
//! and total size (the sum of its mchunks' sizes), the facts the PlayGo calls answer from
//! (shadPS4Plus `core/file_format/playgo_chunk.cpp:16-63`). Every table is checked against the
//! file before it is read.

use crate::constants::magic::{PLAYGO_MAGIC, PLAYGO_MAGIC_PS5};
use crate::constants::playgo as layout;
use crate::model::error::{Error, Reason};

/// The parsed file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayGo {
    /// The size the header declares; 0 means the title does not use PlayGo.
    pub file_size: u32,
    pub chunks: Vec<PlayGoChunk>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayGoChunk {
    pub required_locus: u8,
    pub language_mask: u64,
    pub label: String,
    pub total_size: u64,
}

/// Bytes of the file, or of one of its tables starting at file offset `base`.
struct Reader<'a> {
    file: &'a str,
    base: usize,
    data: &'a [u8],
}

impl<'a> Reader<'a> {
    fn bytes(&self, at: usize, len: usize, field: &str) -> Result<&'a [u8], Error> {
        at.checked_add(len)
            .and_then(|end| self.data.get(at..end))
            .ok_or_else(|| self.error(at, field, Reason::Truncated))
    }

    fn error(&self, at: usize, field: &str, reason: Reason) -> Error {
        Error::new(self.file, (self.base + at) as u64, field, reason)
    }

    fn u16(&self, at: usize, field: &str) -> Result<u16, Error> {
        let bytes = self.bytes(at, 2, field)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&self, at: usize, field: &str) -> Result<u32, Error> {
        let mut out = [0u8; 4];
        out.copy_from_slice(self.bytes(at, 4, field)?);
        Ok(u32::from_le_bytes(out))
    }

    fn u64(&self, at: usize, field: &str) -> Result<u64, Error> {
        let mut out = [0u8; 8];
        out.copy_from_slice(self.bytes(at, 8, field)?);
        Ok(u64::from_le_bytes(out))
    }

    /// Table `index`, refused unless the whole table lies inside the file.
    fn table(&self, index: usize, field: &str) -> Result<Reader<'a>, Error> {
        let at = layout::TABLES + index * 8;
        let offset = self.u32(at, field)? as usize;
        let length = self.u32(at + 4, field)? as usize;
        let data = offset
            .checked_add(length)
            .and_then(|end| self.data.get(offset..end))
            .ok_or_else(|| self.error(at, field, Reason::FieldOutOfRange))?;
        Ok(Reader {
            file: self.file,
            base: offset,
            data,
        })
    }
}

/// Parses `playgo-chunk.dat`'s bytes; `file` names it in errors.
pub fn parse(file: &str, data: &[u8]) -> Result<PlayGo, Error> {
    let reader = Reader {
        file,
        base: 0,
        data,
    };
    let magic = reader.bytes(0, 4, "playgo magic")?;
    if magic != PLAYGO_MAGIC && magic != PLAYGO_MAGIC_PS5 {
        let mut found = [0u8; 4];
        found.copy_from_slice(magic);
        let reason = Reason::BadMagic {
            expected: PLAYGO_MAGIC,
            found,
        };
        return Err(Error::new(file, 0, "playgo magic", reason));
    }
    reader.bytes(0, layout::HEADER_SIZE, "playgo header")?;
    let file_size = reader.u32(layout::FILE_SIZE, "playgo file size")?;
    if file_size as usize > data.len() {
        let reason = Reason::FieldOutOfRange;
        return Err(reader.error(layout::FILE_SIZE, "playgo file size", reason));
    }
    let chunk_count = reader.u16(layout::CHUNK_COUNT, "playgo chunk count")? as usize;
    let mchunk_count = reader.u16(layout::MCHUNK_COUNT, "playgo mchunk count")? as usize;
    let attrs = reader.table(layout::CHUNK_ATTRS, "playgo chunk attributes")?;
    let lists = reader.table(layout::CHUNK_MCHUNKS, "playgo chunk mchunks")?;
    let labels = reader.table(layout::CHUNK_LABELS, "playgo chunk labels")?;
    let sizes = reader.table(layout::MCHUNK_ATTRS, "playgo mchunk attributes")?;
    let capacity = attrs.data.len() / layout::CHUNK_ATTR_SIZE;
    let mut chunks = Vec::with_capacity(chunk_count.min(capacity));
    for index in 0..chunk_count {
        let at = index * layout::CHUNK_ATTR_SIZE;
        let field = "playgo chunk attribute";
        let required_locus = attrs.bytes(at + layout::ATTR_REQUIRED_LOCUS, 1, field)?[0];
        let count = attrs.u16(at + layout::ATTR_MCHUNK_COUNT, field)? as usize;
        let language_mask = attrs.u64(at + layout::ATTR_LANGUAGE_MASK, field)?;
        let list = attrs.u32(at + layout::ATTR_MCHUNKS_OFFSET, field)? as usize;
        let label_at = attrs.u32(at + layout::ATTR_LABEL_OFFSET, field)? as usize;
        let mut total_size = 0u64;
        for slot in 0..count {
            let id = lists.u16(list + slot * 2, "playgo chunk mchunk id")? as usize;
            if id >= mchunk_count {
                let reason = Reason::FieldOutOfRange;
                return Err(lists.error(list + slot * 2, "playgo chunk mchunk id", reason));
            }
            let size_at = id * layout::MCHUNK_ATTR_SIZE + layout::MCHUNK_SIZE;
            let size = sizes.u64(size_at, "playgo mchunk size")? & layout::MCHUNK_SIZE_MASK;
            total_size = total_size.saturating_add(size);
        }
        chunks.push(PlayGoChunk {
            required_locus,
            language_mask,
            label: label(&labels, label_at)?,
            total_size,
        });
    }
    Ok(PlayGo { file_size, chunks })
}

/// The NUL-terminated label at `at` in the labels table.
fn label(labels: &Reader<'_>, at: usize) -> Result<String, Error> {
    let truncated = || labels.error(at, "playgo chunk label", Reason::Truncated);
    let rest = labels.data.get(at..).ok_or_else(truncated)?;
    let end = rest
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(truncated)?;
    Ok(String::from_utf8_lossy(&rest[..end]).into_owned())
}
