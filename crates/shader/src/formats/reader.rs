use crate::constants::{DWORD_BYTES, FIELD_INSTRUCTION, FIELD_LITERAL};
use crate::model::{Error, Generation};

/// A little-endian dword cursor over shader code.
pub(super) struct Reader<'a> {
    code: &'a [u8],
    offset: usize,
    generation: Generation,
}

impl<'a> Reader<'a> {
    pub fn new(code: &'a [u8], generation: Generation) -> Self {
        Self {
            code,
            offset: 0,
            generation,
        }
    }

    pub fn offset(&self) -> usize {
        self.offset
    }

    fn take(&mut self, field: &'static str) -> Result<u32, Error> {
        let bytes = self
            .code
            .get(self.offset..self.offset + DWORD_BYTES)
            .and_then(|bytes| <[u8; DWORD_BYTES]>::try_from(bytes).ok())
            .ok_or_else(|| Error::decode(self.generation, self.offset, field, "truncated dword"))?;
        self.offset += DWORD_BYTES;
        Ok(u32::from_le_bytes(bytes))
    }

    /// The next instruction dword.
    pub fn word(&mut self) -> Result<u32, Error> {
        self.take(FIELD_INSTRUCTION)
    }

    /// The literal dword that follows an instruction using operand 255.
    pub fn literal(&mut self) -> Result<u32, Error> {
        self.take(FIELD_LITERAL)
    }
}
