//! Checked DWARF integer and encoded-pointer primitives.

use crate::constants::{DW_EH_PE_DATAREL, DW_EH_PE_INDIRECT, DW_EH_PE_OMIT, DW_EH_PE_PCREL};
use crate::formats::address;
use crate::model::{ElfImage, Error};

pub struct Reader<'a> {
    pub file: &'a str,
    pub data: &'a [u8],
    pub base: u64,
    pub cursor: usize,
}

impl<'a> Reader<'a> {
    pub fn new(file: &'a str, data: &'a [u8], base: u64) -> Self {
        Self {
            file,
            data,
            base,
            cursor: 0,
        }
    }

    pub fn byte(&mut self, field: &str) -> Result<u8, Error> {
        let value = *self
            .data
            .get(self.cursor)
            .ok_or_else(|| self.error(field, "truncated byte"))?;
        self.cursor += 1;
        Ok(value)
    }

    pub fn uleb(&mut self, field: &str) -> Result<u64, Error> {
        let mut value = 0u64;
        for shift in (0..70).step_by(7) {
            let byte = self.byte(field)?;
            if shift == 63 && byte > 1 {
                return Err(self.error(field, "ULEB128 overflow"));
            }
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(self.error(field, "ULEB128 overflow"))
    }

    pub fn sleb(&mut self, field: &str) -> Result<i64, Error> {
        let mut value = 0u64;
        for shift in (0..70).step_by(7) {
            let byte = self.byte(field)?;
            if shift == 63 && !matches!(byte, 0 | 0x7f) {
                return Err(self.error(field, "SLEB128 overflow"));
            }
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                let bits = shift + 7;
                return Ok(if bits < 64 && byte & 0x40 != 0 {
                    (value | (!0u64 << bits)) as i64
                } else {
                    value as i64
                });
            }
        }
        Err(self.error(field, "SLEB128 overflow"))
    }

    pub fn encoded(&mut self, encoding: u8, data_base: u64, field: &str) -> Result<u64, Error> {
        if encoding == DW_EH_PE_OMIT {
            return Err(self.error(field, "DW_EH_PE_omit has no value"));
        }
        let at = self
            .base
            .checked_add(self.cursor as u64)
            .ok_or_else(|| self.error(field, "pointer address overflow"))?;
        let signed = matches!(encoding & 0x0f, 0x09..=0x0c);
        let raw = match encoding & 0x0f {
            0x00 | 0x04 | 0x0c => self.fixed(8, field)?,
            0x01 => self.uleb(field)?,
            0x02 | 0x0a => self.fixed(2, field)?,
            0x03 | 0x0b => self.fixed(4, field)?,
            0x09 => self.sleb(field)? as u64,
            form => {
                return Err(self.error(field, format!("unsupported DW_EH_PE format 0x{form:x}")));
            }
        };
        let displacement = if signed {
            sign_extend(raw, encoding & 0x0f)
        } else {
            raw as i64
        };
        let base = match encoding & 0x70 {
            0 => 0,
            DW_EH_PE_PCREL => at,
            DW_EH_PE_DATAREL => data_base,
            app => {
                return Err(
                    self.error(field, format!("unsupported DW_EH_PE application 0x{app:x}"))
                );
            }
        };
        add_signed(base, displacement).ok_or_else(|| self.error(field, "encoded pointer overflow"))
    }

    fn fixed(&mut self, size: usize, field: &str) -> Result<u64, Error> {
        let end = self
            .cursor
            .checked_add(size)
            .ok_or_else(|| self.error(field, "size overflow"))?;
        let bytes = self
            .data
            .get(self.cursor..end)
            .ok_or_else(|| self.error(field, "truncated value"))?;
        self.cursor = end;
        Ok(bytes
            .iter()
            .enumerate()
            .fold(0, |v, (i, b)| v | (u64::from(*b) << (i * 8))))
    }

    pub fn error(&self, field: &str, reason: impl Into<String>) -> Error {
        Error::new(
            self.file,
            self.base.saturating_add(self.cursor as u64),
            field,
            reason,
        )
    }
}

pub fn resolve_indirect(
    image: &ElfImage,
    bytes: &[u8],
    encoding: u8,
    value: u64,
    field: &str,
) -> Result<u64, Error> {
    if encoding & DW_EH_PE_INDIRECT == 0 {
        return Ok(value);
    }
    let raw = address::virtual_bytes(image, bytes, value, 8, field)?;
    let mut word = [0; 8];
    word.copy_from_slice(raw);
    Ok(u64::from_le_bytes(word))
}

fn sign_extend(value: u64, form: u8) -> i64 {
    match form {
        0x0a => i64::from(value as i16),
        0x0b => i64::from(value as i32),
        _ => value as i64,
    }
}

fn add_signed(base: u64, value: i64) -> Option<u64> {
    if value >= 0 {
        base.checked_add(value as u64)
    } else {
        base.checked_sub(value.unsigned_abs())
    }
}
