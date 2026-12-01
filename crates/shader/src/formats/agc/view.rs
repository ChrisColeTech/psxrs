use crate::model::Error;

/// Part of a file. Every read is checked, and every error gives the offset in the file.
#[derive(Clone, Copy)]
pub(super) struct View<'a> {
    pub file: &'a str,
    /// Where this part starts in the file.
    pub base: usize,
    bytes: &'a [u8],
}

impl<'a> View<'a> {
    pub fn new(file: &'a str, bytes: &'a [u8]) -> Self {
        Self {
            file,
            base: 0,
            bytes,
        }
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    pub fn error(&self, offset: usize, field: &'static str, reason: impl Into<String>) -> Error {
        Error::Container {
            file: self.file.to_owned(),
            offset: self.base.saturating_add(offset),
            field,
            reason: reason.into(),
        }
    }

    pub fn part(&self, offset: usize, length: usize, field: &'static str) -> Result<Self, Error> {
        let bytes = offset
            .checked_add(length)
            .and_then(|end| self.bytes.get(offset..end))
            .ok_or_else(|| {
                let text = format!("{length} bytes do not fit in the {} here", self.len());
                self.error(offset, field, text)
            })?;
        Ok(Self {
            file: self.file,
            base: self.base + offset,
            bytes,
        })
    }

    fn array<const N: usize>(&self, offset: usize, field: &'static str) -> Result<[u8; N], Error> {
        let part = self.part(offset, N, field)?;
        <[u8; N]>::try_from(part.bytes).map_err(|_| self.error(offset, field, "truncated"))
    }

    pub fn byte(&self, offset: usize, field: &'static str) -> Result<u8, Error> {
        self.array::<1>(offset, field).map(|[value]| value)
    }

    pub fn half(&self, offset: usize, field: &'static str) -> Result<u16, Error> {
        self.array(offset, field).map(u16::from_le_bytes)
    }

    pub fn word(&self, offset: usize, field: &'static str) -> Result<u32, Error> {
        self.array(offset, field).map(u32::from_le_bytes)
    }

    pub fn long(&self, offset: usize, field: &'static str) -> Result<u64, Error> {
        self.array(offset, field).map(u64::from_le_bytes)
    }

    /// A 32-bit length or offset.
    pub fn size(&self, offset: usize, field: &'static str) -> Result<usize, Error> {
        self.word(offset, field).map(|value| value as usize)
    }

    /// A 64-bit length or offset.
    pub fn wide_size(&self, offset: usize, field: &'static str) -> Result<usize, Error> {
        let value = self.long(offset, field)?;
        usize::try_from(value)
            .map_err(|_| self.error(offset, field, format!("0x{value:x} is too large")))
    }

    pub fn expect(&self, offset: usize, magic: &[u8], field: &'static str) -> Result<(), Error> {
        let found = self.part(offset, magic.len(), field)?;
        if found.bytes == magic {
            return Ok(());
        }
        let text = format!("expected {magic:02x?}, found {:02x?}", found.bytes);
        Err(self.error(offset, field, text))
    }
}
