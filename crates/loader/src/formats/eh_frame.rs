//! GNU EH header and bounded `.eh_frame` record walking.

use std::collections::BTreeMap;

use crate::constants::{MAX_EH_RECORDS, MAX_FUNCTIONS, PT_GNU_EH_FRAME, PT_LOAD};
use crate::formats::{address, bytes, dwarf, eh_cie, eh_fde, eh_pointer, eh_table};
use crate::model::{ElfImage, Error, FdeSigns};

/// Reads the unwind records, and says which signs of removed functions they had.
pub fn parse(image: &mut ElfImage, data: &[u8]) -> Result<FdeSigns, Error> {
    let Some(segment) = image
        .segments
        .iter()
        .find(|segment| segment.kind == PT_GNU_EH_FRAME)
        .copied()
    else {
        return Ok(FdeSigns::default());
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
    let mut reader = dwarf::Reader::new(&image.file, &header[4..], segment.address + 4);
    let frame = eh_pointer::parse(
        image,
        data,
        &mut reader,
        header[1],
        segment.address,
        "EH frame pointer",
    )?;
    let count = reader.encoded(header[2], segment.address, "FDE count")?;
    let count =
        usize::try_from(count).map_err(|_| reader.error("FDE count", "count does not fit host"))?;
    if count > MAX_FUNCTIONS {
        return Err(reader.error("FDE count", "function limit exceeded"));
    }
    let mut table = Vec::with_capacity(count);
    for _ in 0..count {
        let mut field = |name: &str| {
            let (encoding, base) = (header[3], segment.address);
            eh_pointer::parse(image, data, &mut reader, encoding, base, name)
        };
        table.push((field("FDE table start")?, field("FDE table address")?));
    }
    let mut roots: Vec<u64> = table.iter().map(|(start, _)| *start).collect();
    roots.sort_unstable();
    roots.dedup();
    image.eh_frame_roots = roots;
    parse_records(image, data, frame, segment.address)?;
    Ok(eh_table::keep_functions(image, &table, segment.address))
}

fn parse_records(
    image: &mut ElfImage,
    bytes: &[u8],
    start: u64,
    data_base: u64,
) -> Result<(), Error> {
    let segment = image
        .segments
        .iter()
        .find(|segment| {
            segment.kind == PT_LOAD
                && start >= segment.address
                && start < segment.address.saturating_add(segment.file_size)
        })
        .copied()
        .ok_or_else(|| {
            Error::new(
                &image.file,
                start,
                "EH frame pointer",
                "range leaves PT_LOAD",
            )
        })?;
    let size = segment.address + segment.file_size - start;
    let data = address::virtual_bytes(image, bytes, start, size, "EH frame records")?;
    let mut cursor = 0usize;
    let mut cie_by_address = BTreeMap::new();
    while cursor < data.len() {
        if image.cies.len() + image.fdes.len() >= MAX_EH_RECORDS {
            return Err(Error::new(
                &image.file,
                start + cursor as u64,
                "EH frame records",
                "record limit exceeded",
            ));
        }
        let record_at = cursor;
        let length = read_u32(&image.file, data, cursor, start, "EH record length")? as usize;
        cursor += 4;
        if length == 0 {
            break;
        }
        if length == u32::MAX as usize {
            return Err(Error::new(
                &image.file,
                start + record_at as u64,
                "EH record length",
                "DWARF64 records unsupported",
            ));
        }
        let end = cursor
            .checked_add(length)
            .filter(|end| *end <= data.len())
            .ok_or_else(|| {
                Error::new(
                    &image.file,
                    start + record_at as u64,
                    "EH record",
                    "record leaves section",
                )
            })?;
        let id = read_u32(&image.file, data, cursor, start, "CIE pointer")?;
        if id == 0 {
            let cie = eh_cie::parse(
                image,
                bytes,
                &data[cursor + 4..end],
                start + cursor as u64 + 4,
                data_base,
            )?;
            cie_by_address.insert(start + record_at as u64, image.cies.len());
            image.cies.push(cie);
        } else {
            let pointer_at = start + cursor as u64;
            let cie_address = pointer_at.checked_sub(u64::from(id)).ok_or_else(|| {
                Error::new(
                    &image.file,
                    pointer_at,
                    "FDE CIE pointer",
                    "pointer underflow",
                )
            })?;
            let cie_index = *cie_by_address.get(&cie_address).ok_or_else(|| {
                Error::new(&image.file, pointer_at, "FDE CIE pointer", "CIE not found")
            })?;
            image.fdes.push(eh_fde::parse(
                image,
                bytes,
                &data[cursor + 4..end],
                start + record_at as u64,
                start + cursor as u64 + 4,
                data_base,
                cie_index,
            )?);
        }
        cursor = end;
    }
    Ok(())
}

fn read_u32(file: &str, data: &[u8], at: usize, base: u64, field: &str) -> Result<u32, Error> {
    let raw = data
        .get(at..at + 4)
        .ok_or_else(|| Error::new(file, base + at as u64, field, "truncated value"))?;
    let mut value = [0; 4];
    value.copy_from_slice(raw);
    Ok(u32::from_le_bytes(value))
}
