//! Where a module's unwind tables are: the `PT_GNU_EH_FRAME` header and the `.eh_frame` records it
//! points to (up to and including the zero-length terminator). The kernel reports both through
//! `sceKernelGetModuleInfoFromAddr`, and libc's unwinder looks them up there.

use crate::constants::{PT_GNU_EH_FRAME, PT_LOAD};
use crate::formats::{address, bytes, dwarf, eh_pointer};
use crate::model::{ElfImage, Error};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EhRanges {
    pub header_address: u64,
    pub header_size: u64,
    pub frame_address: u64,
    pub frame_size: u64,
}

/// The module's unwind ranges, or `None` when it has no `PT_GNU_EH_FRAME` segment.
pub fn ranges(image: &ElfImage, data: &[u8]) -> Result<Option<EhRanges>, Error> {
    let Some(segment) = image
        .segments
        .iter()
        .find(|segment| segment.kind == PT_GNU_EH_FRAME)
        .copied()
    else {
        return Ok(None);
    };
    let header = bytes::range(
        &image.file,
        data,
        segment.offset,
        segment.file_size,
        "EH header",
    )?;
    if header.len() < 4 {
        return Err(Error::new(
            &image.file,
            segment.offset,
            "EH header",
            "truncated header",
        ));
    }
    let mut reader = dwarf::Reader::new(&image.file, &header[4..], segment.address + 4);
    let frame = eh_pointer::parse(
        image,
        data,
        &mut reader,
        header[1],
        segment.address,
        "EH frame pointer",
    )?;
    let load = image
        .segments
        .iter()
        .find(|load| {
            load.kind == PT_LOAD
                && frame >= load.address
                && frame < load.address.saturating_add(load.file_size)
        })
        .ok_or_else(|| {
            Error::new(
                &image.file,
                frame,
                "EH frame pointer",
                "range leaves PT_LOAD",
            )
        })?;
    let available = load.address + load.file_size - frame;
    let records = address::virtual_bytes(image, data, frame, available, "EH frame records")?;
    let mut cursor = 0usize;
    while let Some(raw) = records.get(cursor..cursor + 4) {
        let length = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as usize;
        cursor += 4;
        if length == 0 {
            break;
        }
        cursor = cursor.saturating_add(length).min(records.len());
    }
    Ok(Some(EhRanges {
        header_address: segment.address,
        header_size: segment.memory_size.max(segment.file_size),
        frame_address: frame,
        frame_size: cursor as u64,
    }))
}
