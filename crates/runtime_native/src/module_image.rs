use crate::RuntimeError;
use crate::constants::{MAX_SEGMENTS, MODULE_HEADER_BYTES, MODULE_MAGIC, SEGMENT_HEADER_BYTES};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Section {
    pub address: u64,
    pub flags: u32,
    pub file_size: usize,
    pub patch_ranges: Vec<(usize, usize)>,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ModuleImage {
    pub base: u64,
    pub entry: u64,
    pub sections: Vec<Section>,
}

pub(crate) fn parse(name: &str, bytes: &[u8]) -> Result<ModuleImage, RuntimeError> {
    if bytes.get(..8) != Some(MODULE_MAGIC) {
        return Err(error(name, 0, "module magic"));
    }
    let base = read_u64(name, bytes, 8, "base")?;
    let entry = read_u64(name, bytes, 16, "entry")?;
    let count = read_u32(name, bytes, 24, "segment count")? as usize;
    if count == 0 || count > MAX_SEGMENTS {
        return Err(error(name, 24, "invalid segment count"));
    }
    let mut offset = MODULE_HEADER_BYTES;
    let mut sections = Vec::with_capacity(count);
    for _ in 0..count {
        let address = read_u64(name, bytes, offset, "segment address")?;
        let size = read_u64(name, bytes, offset + 8, "segment size")?;
        let file_size = read_u64(name, bytes, offset + 16, "segment file size")?;
        let flags = read_u32(name, bytes, offset + 24, "segment flags")?;
        let range_count = read_u32(name, bytes, offset + 28, "segment patch count")? as usize;
        if flags == 0 || flags & !7 != 0 {
            return Err(error(name, offset + 16, "invalid segment flags"));
        }
        let size =
            usize::try_from(size).map_err(|_| error(name, offset + 8, "segment overflow"))?;
        let file_size = usize::try_from(file_size)
            .map_err(|_| error(name, offset + 16, "segment file size overflow"))?;
        if file_size > size {
            return Err(error(
                name,
                offset + 16,
                "segment file size exceeds memory size",
            ));
        }
        offset = offset
            .checked_add(SEGMENT_HEADER_BYTES)
            .ok_or_else(|| error(name, offset, "segment header overflow"))?;
        let end = offset
            .checked_add(size)
            .ok_or_else(|| error(name, offset, "segment range overflow"))?;
        let data = bytes
            .get(offset..end)
            .ok_or_else(|| error(name, offset, "segment outside image"))?;
        offset = end;
        let mut patch_ranges = Vec::with_capacity(range_count);
        for _ in 0..range_count {
            let start = read_u64(name, bytes, offset, "patch start")?;
            let size = read_u64(name, bytes, offset + 8, "patch size")?;
            let end = start
                .checked_add(size)
                .filter(|end| *end <= data.len() as u64)
                .ok_or_else(|| error(name, offset, "patch outside segment"))?;
            patch_ranges.push((start as usize, end as usize));
            offset += 16;
        }
        sections.push(Section {
            address,
            flags,
            file_size,
            patch_ranges,
            bytes: data.to_vec(),
        });
    }
    if offset != bytes.len() {
        return Err(error(name, offset, "trailing module bytes"));
    }
    sections.sort_by_key(|section| section.address);
    for section in &sections {
        section
            .address
            .checked_add(section.bytes.len() as u64)
            .ok_or_else(|| error(name, 0, "segment address overflow"))?;
    }
    if !sections.iter().any(|section| {
        section.flags & 1 != 0
            && entry >= section.address
            && entry < section.address + section.bytes.len() as u64
    }) {
        return Err(error(name, 16, "entry outside executable segment"));
    }
    Ok(ModuleImage {
        base,
        entry,
        sections,
    })
}

fn read_u64(name: &str, bytes: &[u8], offset: usize, field: &str) -> Result<u64, RuntimeError> {
    let value = bytes
        .get(offset..offset + 8)
        .ok_or_else(|| error(name, offset, field))?;
    let mut array = [0; 8];
    array.copy_from_slice(value);
    Ok(u64::from_le_bytes(array))
}

fn read_u32(name: &str, bytes: &[u8], offset: usize, field: &str) -> Result<u32, RuntimeError> {
    let value = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| error(name, offset, field))?;
    let mut array = [0; 4];
    array.copy_from_slice(value);
    Ok(u32::from_le_bytes(array))
}

fn error(name: &str, offset: usize, detail: &str) -> RuntimeError {
    RuntimeError::new("module image", format!("{name}@{offset:#x}"), detail)
}
