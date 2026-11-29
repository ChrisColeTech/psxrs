use crate::RuntimeError;
use crate::constants::{MAX_SEGMENTS, MODULE_HEADER_BYTES, MODULE_MAGIC, SEGMENT_HEADER_BYTES};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Section {
    pub address: u64,
    pub flags: u32,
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
        let flags = read_u32(name, bytes, offset + 16, "segment flags")?;
        if flags == 0 || flags & !7 != 0 {
            return Err(error(name, offset + 16, "invalid segment flags"));
        }
        let size =
            usize::try_from(size).map_err(|_| error(name, offset + 8, "segment overflow"))?;
        offset = offset
            .checked_add(SEGMENT_HEADER_BYTES)
            .ok_or_else(|| error(name, offset, "segment header overflow"))?;
        let end = offset
            .checked_add(size)
            .ok_or_else(|| error(name, offset, "segment range overflow"))?;
        let data = bytes
            .get(offset..end)
            .ok_or_else(|| error(name, offset, "segment outside image"))?;
        sections.push(Section {
            address,
            flags,
            bytes: data.to_vec(),
        });
        offset = end;
    }
    if offset != bytes.len() {
        return Err(error(name, offset, "trailing module bytes"));
    }
    sections.sort_by_key(|section| section.address);
    for pair in sections.windows(2) {
        let end = pair[0]
            .address
            .checked_add(pair[0].bytes.len() as u64)
            .ok_or_else(|| error(name, 0, "segment address overflow"))?;
        if end > pair[1].address {
            return Err(error(name, 0, "overlapping segments"));
        }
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
