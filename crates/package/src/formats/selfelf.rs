//! SELF to ELF unwrapping (docs/02 section 2.10): a 32-byte header, a table of 32-byte segment
//! entries, then the ELF header and program headers. Each blocked entry carries one program
//! header's file bytes; encrypted or compressed entries are refused by name, and section
//! headers are dropped.

use crate::constants::magic;
use crate::model::error::{Error, Reason};

const ELF_MAGIC: [u8; 4] = [0x7F, 0x45, 0x4C, 0x46];
const PROP_ENCRYPTED: u64 = 1 << 1;
const PROP_COMPRESSED: u64 = 1 << 3;
const PROP_BLOCKED: u64 = 1 << 11;
const PT_SCE_VERSION: u32 = 0x6FFF_FF01;
const PHDR_SIZE: usize = 56;
const ELF_HEADER_SIZE: usize = 0x40;
const ENTRY_SIZE: usize = 0x20;

fn u16_le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn u64_le(b: &[u8], at: usize) -> u64 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(raw)
}

/// Whether the bytes start with either console's SELF magic.
pub fn is_self(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && (bytes[..4] == magic::SELF_MAGIC_PS4 || bytes[..4] == magic::SELF_MAGIC_PS5)
}

/// Whether the bytes start with the ELF magic.
pub fn is_elf(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes[..4] == ELF_MAGIC
}

struct Phdr {
    kind: u32,
    offset: u64,
    filesz: u64,
}

/// Unwraps a SELF into the plain ELF: blocked entries land at their program headers' offsets,
/// the library-version segment is taken from after the last blocked entry, and the section
/// header fields are zeroed.
pub fn unwrap(file: &str, self_bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let bad = |field: &str| Error::new(file, 0, field, Reason::NotASource);
    if !is_self(self_bytes) {
        return Err(bad("SELF magic"));
    }
    let entry_count = usize::from(u16_le(self_bytes, 0x18));
    let elf_off = ENTRY_SIZE + entry_count * ENTRY_SIZE;
    let elf = self_bytes
        .get(elf_off..)
        .ok_or_else(|| Error::new(file, elf_off as u64, "entry table", Reason::Truncated))?;
    if !is_elf(elf) || elf.len() < ELF_HEADER_SIZE {
        return Err(Error::new(
            file,
            elf_off as u64,
            "ELF header",
            Reason::NotASource,
        ));
    }
    let phoff = u64_le(elf, 0x20);
    let phentsize = usize::from(u16_le(elf, 0x36));
    let phnum = usize::from(u16_le(elf, 0x38));
    if phentsize != PHDR_SIZE || phnum == 0 {
        return Err(Error::new(
            file,
            elf_off as u64 + 0x36,
            "program header table",
            Reason::FieldOutOfRange,
        ));
    }
    if phoff < ELF_HEADER_SIZE as u64 {
        return Err(Error::new(
            file,
            elf_off as u64 + 0x20,
            "program header offset",
            Reason::FieldOutOfRange,
        ));
    }
    let headers_end = usize::try_from(phoff)
        .ok()
        .and_then(|at| at.checked_add(phnum * PHDR_SIZE))
        .ok_or_else(|| Error::new(file, elf_off as u64, "program headers", Reason::Truncated))?;
    let headers = elf
        .get(..headers_end)
        .ok_or_else(|| Error::new(file, elf_off as u64, "program headers", Reason::Truncated))?;
    let phdrs: Vec<Phdr> = (0..phnum)
        .map(|i| Phdr {
            kind: u32_le(headers, phoff as usize + i * PHDR_SIZE),
            offset: u64_le(headers, phoff as usize + i * PHDR_SIZE + 8),
            filesz: u64_le(headers, phoff as usize + i * PHDR_SIZE + 32),
        })
        .collect();
    // Segments keep their ELF offsets, so the output stays about the SELF's size; anything far
    // larger is a corrupt header, not a bigger allocation.
    let max_len = (self_bytes.len() as u64)
        .saturating_mul(2)
        .saturating_add(1 << 20);
    let mut out_len = headers_end as u64;
    for phdr in &phdrs {
        let end = phdr
            .offset
            .checked_add(phdr.filesz)
            .filter(|&end| end <= max_len)
            .ok_or_else(|| {
                Error::new(
                    file,
                    elf_off as u64,
                    "program header extent",
                    Reason::FieldOutOfRange,
                )
            })?;
        out_len = out_len.max(end);
    }
    let mut out = vec![0u8; out_len as usize];
    out[..headers_end].copy_from_slice(headers);
    out[0x28..0x30].fill(0);
    out[0x3A..0x40].fill(0);

    let mut covered = vec![false; phnum];
    let mut last_blocked_end = 0u64;
    for index in 0..entry_count {
        let at = ENTRY_SIZE + index * ENTRY_SIZE;
        let record = &self_bytes[at..at + ENTRY_SIZE];
        let props = u64_le(record, 0);
        let offset = u64_le(record, 8);
        let filesz = u64_le(record, 16);
        if props & PROP_BLOCKED == 0 {
            continue;
        }
        let phdr_index = ((props >> 20) & 0xFFF) as usize;
        if props & (PROP_ENCRYPTED | PROP_COMPRESSED) != 0 {
            let what = if props & PROP_ENCRYPTED != 0 {
                "encrypted"
            } else {
                "compressed"
            };
            return Err(Error::new(
                file,
                at as u64,
                "SELF segment",
                Reason::UnsupportedFeature(format!(
                    "SELF segment {phdr_index} is {what} (properties {props:#x})"
                )),
            ));
        }
        let phdr = phdrs
            .get(phdr_index)
            .ok_or_else(|| Error::new(file, at as u64, "SELF entry", Reason::FieldOutOfRange))?;
        if filesz != phdr.filesz {
            return Err(Error::new(
                file,
                at as u64,
                "SELF entry size",
                Reason::FieldOutOfRange,
            ));
        }
        let end = offset
            .checked_add(filesz)
            .and_then(|end| self_bytes.get(offset as usize..end as usize));
        let data =
            end.ok_or_else(|| Error::new(file, offset, "SELF segment data", Reason::Truncated))?;
        out[phdr.offset as usize..(phdr.offset + filesz) as usize].copy_from_slice(data);
        covered[phdr_index] = true;
        last_blocked_end = last_blocked_end.max(offset + filesz);
    }
    if !covered.iter().any(|&done| done) {
        return Err(Error::new(file, 0, "blocked segments", Reason::NotASource));
    }
    for (index, phdr) in phdrs.iter().enumerate() {
        if covered[index] || phdr.kind != PT_SCE_VERSION || phdr.filesz == 0 {
            continue;
        }
        let end = last_blocked_end
            .checked_add(phdr.filesz)
            .and_then(|end| self_bytes.get(last_blocked_end as usize..end as usize));
        if let Some(data) = end {
            out[phdr.offset as usize..(phdr.offset + phdr.filesz) as usize].copy_from_slice(data);
        }
    }
    Ok(out)
}

/// The ELF type field: 0xFE10 for a main executable, 0xFE18 for a module.
pub fn elf_type(elf: &[u8]) -> Option<u16> {
    if elf.len() >= 0x12 {
        Some(u16_le(elf, 0x10))
    } else {
        None
    }
}
