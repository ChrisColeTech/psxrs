//! Standard and SCE dynamic-table parsing.

use crate::constants::*;
use crate::formats::{bytes, relocations, symbols};
use crate::model::{ElfImage, Error};

pub fn parse(image: &mut ElfImage, data: &[u8]) -> Result<(), Error> {
    let Some(segment) = image
        .segments
        .iter()
        .find(|segment| segment.kind == PT_DYNAMIC)
        .copied()
    else {
        return Ok(());
    };
    if segment.file_size % DYNAMIC_ENTRY_SIZE as u64 != 0 {
        return Err(Error::new(
            &image.file,
            segment.offset,
            "dynamic table",
            "size is not a multiple of 16",
        ));
    }
    let count = usize::try_from(segment.file_size / DYNAMIC_ENTRY_SIZE as u64).map_err(|_| {
        Error::new(
            &image.file,
            segment.offset,
            "dynamic table",
            "too many entries",
        )
    })?;
    if count > MAX_DYNAMIC_ENTRIES {
        return Err(Error::new(
            &image.file,
            segment.offset,
            "dynamic table",
            "entry limit exceeded",
        ));
    }
    let mut terminated = false;
    for index in 0..count {
        let at = segment.offset + (index * DYNAMIC_ENTRY_SIZE) as u64;
        let tag = bytes::i64(&image.file, data, at, "dynamic tag")?;
        let value = bytes::u64(&image.file, data, at + 8, "dynamic value")?;
        image.dynamic.entries.push((tag, value));
        if tag == DT_NULL {
            terminated = true;
            break;
        }
    }
    if !terminated {
        return Err(Error::new(
            &image.file,
            segment.offset,
            "dynamic table",
            "missing DT_NULL terminator",
        ));
    }
    symbols::parse(image, data)?;
    relocations::parse(image, data)?;
    parse_init_roots(image, data)?;
    Ok(())
}

pub fn first(image: &ElfImage, tags: &[i64]) -> Option<u64> {
    tags.iter().find_map(|tag| {
        image
            .dynamic
            .entries
            .iter()
            .find_map(|(found, value)| (found == tag).then_some(*value))
    })
}

pub fn values<'a>(image: &'a ElfImage, tags: &'a [i64]) -> impl Iterator<Item = u64> + 'a {
    image
        .dynamic
        .entries
        .iter()
        .filter(move |(found, _)| tags.contains(found))
        .map(|(_, value)| *value)
}

fn parse_init_roots(image: &mut ElfImage, data: &[u8]) -> Result<(), Error> {
    if let Some(init) = first(image, &[DT_INIT]) {
        image.dynamic.init_roots.push(init);
    }
    let Some(address) = first(image, &[DT_INIT_ARRAY]) else {
        return Ok(());
    };
    let size = first(image, &[DT_INIT_ARRAYSZ]).ok_or_else(|| {
        Error::new(
            &image.file,
            address,
            "DT_INIT_ARRAY",
            "missing DT_INIT_ARRAYSZ",
        )
    })?;
    if size % 8 != 0 {
        return Err(Error::new(
            &image.file,
            address,
            "DT_INIT_ARRAYSZ",
            "size is not a multiple of eight",
        ));
    }
    let table = crate::formats::address::virtual_bytes(image, data, address, size, "init array")?;
    for (index, chunk) in table.as_chunks::<8>().0.iter().enumerate() {
        let slot = address + index as u64 * 8;
        let raw = u64::from_le_bytes(*chunk);
        let root = relocated_root(image, slot, raw).unwrap_or(raw);
        if root != 0 {
            image.dynamic.init_roots.push(root);
        }
    }
    Ok(())
}

fn relocated_root(image: &ElfImage, slot: u64, raw: u64) -> Option<u64> {
    let relocation = image
        .dynamic
        .relocations
        .iter()
        .find(|relocation| relocation.offset == slot)?;
    let symbol = image
        .dynamic
        .symbols
        .get(relocation.symbol as usize)
        .filter(|symbol| symbol.section != SHN_UNDEF)
        .map_or(0, |symbol| symbol.value);
    let addend = relocation.addend.unwrap_or(raw as i64);
    symbol.checked_add_signed(addend)
}
