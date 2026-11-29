//! SysV and GNU symbol-hash table validation and symbol counts.

use crate::constants::MAX_SYMBOLS;
use crate::formats::address;
use crate::model::{ElfImage, Error};

pub fn sysv_count(
    image: &ElfImage,
    data: &[u8],
    sce: bool,
    address_at: u64,
) -> Result<usize, Error> {
    let header = table(image, data, sce, address_at, 8, "SysV hash header")?;
    let buckets = read_u32(header, 0) as u64;
    let chains = read_u32(header, 4) as u64;
    if chains as usize > MAX_SYMBOLS {
        return Err(Error::new(
            &image.file,
            address_at,
            "SysV hash chains",
            "symbol limit exceeded",
        ));
    }
    let size = buckets
        .checked_add(chains)
        .and_then(|words| words.checked_mul(4))
        .and_then(|bytes| bytes.checked_add(8))
        .ok_or_else(|| Error::new(&image.file, address_at, "SysV hash", "size overflow"))?;
    table(image, data, sce, address_at, size, "SysV hash table")?;
    Ok(chains as usize)
}

pub fn gnu_count(image: &ElfImage, data: &[u8], address_at: u64) -> Result<usize, Error> {
    let segment = image
        .segments
        .iter()
        .find(|segment| {
            segment.kind == crate::constants::PT_LOAD
                && address_at >= segment.address
                && address_at < segment.address.saturating_add(segment.file_size)
        })
        .ok_or_else(|| Error::new(&image.file, address_at, "GNU hash", "range leaves PT_LOAD"))?;
    let remaining = segment.file_size - (address_at - segment.address);
    let data = address::virtual_bytes(image, data, address_at, remaining, "GNU hash table")?;
    if data.len() < 16 {
        return Err(Error::new(
            &image.file,
            address_at,
            "GNU hash",
            "truncated header",
        ));
    }
    let buckets = read_u32(data, 0) as usize;
    let symbol_base = read_u32(data, 4) as usize;
    let bloom_words = read_u32(data, 8) as usize;
    let bucket_at = 16usize
        .checked_add(bloom_words.checked_mul(8).ok_or_else(|| {
            Error::new(&image.file, address_at, "GNU hash bloom", "size overflow")
        })?)
        .ok_or_else(|| Error::new(&image.file, address_at, "GNU hash", "size overflow"))?;
    let chain_at = bucket_at
        .checked_add(buckets.checked_mul(4).ok_or_else(|| {
            Error::new(&image.file, address_at, "GNU hash buckets", "size overflow")
        })?)
        .ok_or_else(|| Error::new(&image.file, address_at, "GNU hash", "size overflow"))?;
    let bucket_data = data
        .get(bucket_at..chain_at)
        .ok_or_else(|| Error::new(&image.file, address_at, "GNU hash buckets", "truncated"))?;
    let largest = bucket_data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word) as usize)
        .max()
        .unwrap_or(symbol_base);
    if largest < symbol_base {
        return Ok(symbol_base);
    }
    let mut symbol = largest;
    loop {
        if symbol >= MAX_SYMBOLS {
            return Err(Error::new(
                &image.file,
                address_at,
                "GNU hash chains",
                "symbol limit exceeded",
            ));
        }
        let offset = chain_at + (symbol - symbol_base) * 4;
        let chain = data
            .get(offset..offset + 4)
            .ok_or_else(|| Error::new(&image.file, address_at, "GNU hash chain", "truncated"))?;
        symbol += 1;
        if read_u32(chain, 0) & 1 != 0 {
            return Ok(symbol);
        }
    }
}

fn table<'a>(
    image: &ElfImage,
    data: &'a [u8],
    sce: bool,
    at: u64,
    size: u64,
    field: &str,
) -> Result<&'a [u8], Error> {
    if sce {
        address::sce_bytes(image, data, at, size, field)
    } else {
        address::virtual_bytes(image, data, at, size, field)
    }
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}
