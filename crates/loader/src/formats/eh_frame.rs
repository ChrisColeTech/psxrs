//! GNU EH-frame header decoding for FDE function roots.

use crate::constants::PT_GNU_EH_FRAME;
use crate::formats::bytes;
use crate::model::{ElfImage, Error};

pub fn parse(image: &mut ElfImage, data: &[u8]) -> Result<(), Error> {
    let Some(segment) = image
        .segments
        .iter()
        .find(|segment| segment.kind == PT_GNU_EH_FRAME)
        .copied()
    else {
        return Ok(());
    };
    let header = bytes::range(
        &image.file,
        data,
        segment.offset,
        segment.file_size,
        "PT_GNU_EH_FRAME",
    )?;
    if header.len() < 4 || header[0] != 1 {
        return Err(Error::new(
            &image.file,
            segment.offset,
            "EH frame header",
            "unsupported version or truncated header",
        ));
    }
    let mut cursor = 4usize;
    let _eh_frame = decode(
        &image.file,
        header,
        &mut cursor,
        header[1],
        segment.address,
        segment.address,
    )?;
    let count = decode(
        &image.file,
        header,
        &mut cursor,
        header[2],
        segment.address,
        segment.address,
    )?;
    let count = usize::try_from(count).map_err(|_| {
        Error::new(
            &image.file,
            segment.offset,
            "FDE count",
            "count does not fit this host",
        )
    })?;
    if count > crate::constants::MAX_FUNCTIONS {
        return Err(Error::new(
            &image.file,
            segment.offset,
            "FDE count",
            "function limit exceeded",
        ));
    }
    let mut roots = Vec::with_capacity(count);
    for _ in 0..count {
        roots.push(decode(
            &image.file,
            header,
            &mut cursor,
            header[3],
            segment.address,
            segment.address,
        )?);
        let _fde = decode(
            &image.file,
            header,
            &mut cursor,
            header[3],
            segment.address,
            segment.address,
        )?;
    }
    roots.sort_unstable();
    roots.dedup();
    image.eh_frame_roots = roots;
    Ok(())
}

fn decode(
    file: &str,
    data: &[u8],
    cursor: &mut usize,
    encoding: u8,
    section_base: u64,
    address_base: u64,
) -> Result<u64, Error> {
    if encoding == 0xff || encoding & 0x80 != 0 {
        return Err(Error::new(
            file,
            *cursor as u64,
            "EH pointer",
            "unsupported encoding",
        ));
    }
    let at = *cursor;
    let (raw, size) = match encoding & 0x0f {
        0x03 => (read_unsigned(file, data, at, 4)?, 4),
        0x04 => (read_unsigned(file, data, at, 8)?, 8),
        0x0b => (read_signed(file, data, at, 4)? as u64, 4),
        0x0c => (read_signed(file, data, at, 8)? as u64, 8),
        _ => {
            return Err(Error::new(
                file,
                at as u64,
                "EH pointer",
                "unsupported value encoding",
            ));
        }
    };
    *cursor += size;
    let base = match encoding & 0x70 {
        0 => 0,
        0x10 => address_base + at as u64,
        0x30 => section_base,
        _ => {
            return Err(Error::new(
                file,
                at as u64,
                "EH pointer",
                "unsupported relative encoding",
            ));
        }
    };
    Ok(base.wrapping_add(raw))
}

fn read_unsigned(file: &str, data: &[u8], at: usize, size: usize) -> Result<u64, Error> {
    let raw = data
        .get(at..at + size)
        .ok_or_else(|| Error::new(file, at as u64, "EH pointer", "truncated value"))?;
    let mut value = [0u8; 8];
    value[..size].copy_from_slice(raw);
    Ok(u64::from_le_bytes(value))
}

fn read_signed(file: &str, data: &[u8], at: usize, size: usize) -> Result<i64, Error> {
    let value = read_unsigned(file, data, at, size)?;
    Ok(if size == 4 {
        i64::from(value as i32)
    } else {
        value as i64
    })
}
