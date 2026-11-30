//! Strict ELF64 header and program-header parsing.

use crate::constants::*;
use crate::formats::bytes;
use crate::model::{DynamicInfo, ElfImage, Error, Segment};

pub fn parse(file: &str, data: &[u8]) -> Result<ElfImage, Error> {
    let ident = bytes::range(file, data, 0, ELF_HEADER_SIZE as u64, "ELF header")?;
    if &ident[..4] != ELF_MAGIC {
        return Err(Error::new(file, 0, "ELF magic", "expected 7f454c46"));
    }
    if ident[4] != 2 || ident[5] != 1 || ident[6] != 1 {
        return Err(Error::new(
            file,
            4,
            "ELF identity",
            "expected ELF64 little-endian version 1",
        ));
    }
    let elf_type = bytes::u16(file, data, 0x10, "ELF type")?;
    if !matches!(elf_type, ET_SCE_EXEC | ET_SCE_DYNEXEC | ET_SCE_DYNAMIC) {
        return Err(Error::new(
            file,
            0x10,
            "ELF type",
            "unsupported SCE ELF type",
        ));
    }
    if bytes::u16(file, data, 0x12, "ELF machine")? != MACHINE_X86_64 {
        return Err(Error::new(file, 0x12, "ELF machine", "expected x86-64"));
    }
    let entry = bytes::u64(file, data, 0x18, "entry")?;
    let phoff = bytes::u64(file, data, 0x20, "program header offset")?;
    let phentsize = usize::from(bytes::u16(file, data, 0x36, "program header size")?);
    let phnum = usize::from(bytes::u16(file, data, 0x38, "program header count")?);
    if phentsize != PROGRAM_HEADER_SIZE || phnum == 0 || phnum > MAX_PROGRAM_HEADERS {
        return Err(Error::new(
            file,
            0x36,
            "program header table",
            "invalid entry size or count",
        ));
    }
    let table_size = phnum
        .checked_mul(phentsize)
        .ok_or_else(|| Error::new(file, phoff, "program headers", "size overflow"))?;
    bytes::range(file, data, phoff, table_size as u64, "program headers")?;
    let mut segments = Vec::with_capacity(phnum);
    for index in 0..phnum {
        let at = phoff + (index * phentsize) as u64;
        let segment = Segment {
            kind: bytes::u32(file, data, at, "segment type")?,
            flags: bytes::u32(file, data, at + 4, "segment flags")?,
            offset: bytes::u64(file, data, at + 8, "segment offset")?,
            address: bytes::u64(file, data, at + 16, "segment address")?,
            file_size: bytes::u64(file, data, at + 32, "segment file size")?,
            memory_size: bytes::u64(file, data, at + 40, "segment memory size")?,
            alignment: bytes::u64(file, data, at + 48, "segment alignment")?,
        };
        if segment.file_size > segment.memory_size && segment.kind == PT_LOAD {
            return Err(Error::new(
                file,
                at + 32,
                "PT_LOAD size",
                "file size exceeds memory size",
            ));
        }
        bytes::range(
            file,
            data,
            segment.offset,
            segment.file_size,
            "segment data",
        )?;
        segments.push(segment);
    }
    validate_loads(file, &segments)?;
    Ok(ElfImage {
        file: file.to_owned(),
        elf_type,
        entry,
        segments,
        dynamic: DynamicInfo::default(),
        eh_frame_roots: Vec::new(),
        cies: Vec::new(),
        fdes: Vec::new(),
    })
}

fn validate_loads(file: &str, segments: &[Segment]) -> Result<(), Error> {
    let loads: Vec<Segment> = segments
        .iter()
        .copied()
        .filter(|segment| segment.kind == PT_LOAD)
        .collect();
    for (index, left) in loads.iter().enumerate() {
        for right in &loads[index + 1..] {
            if overlaps(
                left.address,
                left.memory_size,
                right.address,
                right.memory_size,
            ) {
                return Err(Error::new(
                    file,
                    right.offset,
                    "PT_LOAD",
                    "virtual ranges overlap",
                ));
            }
        }
    }
    Ok(())
}

fn overlaps(left: u64, left_size: u64, right: u64, right_size: u64) -> bool {
    left_size != 0
        && right_size != 0
        && left < right.saturating_add(right_size)
        && right < left.saturating_add(left_size)
}
