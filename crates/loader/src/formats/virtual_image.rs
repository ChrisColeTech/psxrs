//! A module's loaded bytes laid out at their virtual addresses: every `PT_LOAD` segment's file bytes
//! at `address - base`, gaps and the BSS tail zero. The translator reads jump tables from it.

use crate::constants::PT_LOAD;
use crate::model::{ElfImage, Error};

/// Refuses images whose loaded span is larger than this (a malformed header, not a module).
const MAX_SPAN: u64 = 1 << 31;

pub fn virtual_image(file: &str, image: &ElfImage, data: &[u8]) -> Result<(u64, Vec<u8>), Error> {
    let loads: Vec<_> = image
        .segments
        .iter()
        .filter(|segment| segment.kind == PT_LOAD && segment.file_size > 0)
        .collect();
    let Some(base) = loads.iter().map(|segment| segment.address).min() else {
        return Ok((0, Vec::new()));
    };
    let end = loads
        .iter()
        .filter_map(|segment| segment.address.checked_add(segment.file_size))
        .max()
        .unwrap_or(base);
    let span = end - base;
    if span > MAX_SPAN {
        return Err(Error::new(
            file,
            0,
            "virtual image",
            format!("span {span:#x} too large"),
        ));
    }
    let mut out = vec![0u8; span as usize];
    for segment in loads {
        let source = usize::try_from(segment.offset)
            .ok()
            .zip(usize::try_from(segment.file_size).ok())
            .and_then(|(offset, size)| data.get(offset..offset.checked_add(size)?));
        let Some(bytes) = source else {
            return Err(Error::new(
                file,
                segment.offset,
                "segment file bytes",
                "segment extends past the file",
            ));
        };
        let at = (segment.address - base) as usize;
        out[at..at + bytes.len()].copy_from_slice(bytes);
    }
    Ok((base, out))
}
