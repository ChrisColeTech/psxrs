//! Virtual-address and SCE dynlib-relative file mapping.

use crate::constants::PT_SCE_DYNLIBDATA;
use crate::formats::bytes;
use crate::model::{ElfImage, Error};

pub fn virtual_bytes<'a>(
    image: &ElfImage,
    data: &'a [u8],
    address: u64,
    size: u64,
    field: &str,
) -> Result<&'a [u8], Error> {
    let segment = image
        .segments
        .iter()
        .find(|segment| {
            segment.loaded()
                && address >= segment.address
                && address
                    .checked_add(size)
                    .is_some_and(|end| end <= segment.address.saturating_add(segment.file_size))
        })
        .ok_or_else(|| {
            Error::new(
                &image.file,
                address,
                field,
                "range leaves the mapped segments",
            )
        })?;
    let offset = segment.offset + (address - segment.address);
    bytes::range(&image.file, data, offset, size, field)
}

pub fn sce_bytes<'a>(
    image: &ElfImage,
    data: &'a [u8],
    offset: u64,
    size: u64,
    field: &str,
) -> Result<&'a [u8], Error> {
    let segment = image
        .segments
        .iter()
        .find(|segment| segment.kind == PT_SCE_DYNLIBDATA)
        .ok_or_else(|| Error::new(&image.file, offset, field, "missing PT_SCE_DYNLIBDATA"))?;
    if offset
        .checked_add(size)
        .is_none_or(|end| end > segment.file_size)
    {
        return Err(Error::new(
            &image.file,
            offset,
            field,
            "range leaves PT_SCE_DYNLIBDATA",
        ));
    }
    bytes::range(&image.file, data, segment.offset + offset, size, field)
}

pub fn executable_bytes<'a>(image: &ElfImage, data: &'a [u8], address: u64) -> Option<&'a [u8]> {
    let segment = image.executable_segment(address)?;
    let offset = segment.offset.checked_add(address - segment.address)?;
    let remaining = segment.file_size.checked_sub(address - segment.address)?;
    bytes::range(&image.file, data, offset, remaining, "executable bytes").ok()
}
