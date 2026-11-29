//! String, hash, symbol, module-name, and NID-bearing symbol parsing.

use crate::constants::*;
use crate::formats::{address, bytes, dynamic, hash};
use crate::model::{ElfImage, Error, Symbol};

pub fn parse(image: &mut ElfImage, data: &[u8]) -> Result<(), Error> {
    let sce = dynamic::first(image, &[DT_SCE_STRTAB]).is_some();
    let string_at = dynamic::first(image, &[DT_SCE_STRTAB, DT_STRTAB]);
    let string_size = dynamic::first(image, &[DT_SCE_STRSZ, DT_STRSZ]);
    let symbol_at = dynamic::first(image, &[DT_SCE_SYMTAB, DT_SYMTAB]);
    if string_at.is_none() && symbol_at.is_none() {
        return Ok(());
    }
    let (string_at, string_size, symbol_at) = match (string_at, string_size, symbol_at) {
        (Some(strings), Some(size), Some(symbols)) => (strings, size, symbols),
        _ => {
            return Err(Error::new(
                &image.file,
                0,
                "dynamic symbols",
                "incomplete string or symbol table metadata",
            ));
        }
    };
    let entry_size =
        dynamic::first(image, &[DT_SCE_SYMENT, DT_SYMENT]).unwrap_or(SYMBOL_SIZE as u64);
    if entry_size != SYMBOL_SIZE as u64 {
        return Err(Error::new(
            &image.file,
            symbol_at,
            "symbol entry size",
            "expected 24 bytes",
        ));
    }
    let strings = table(image, data, sce, string_at, string_size, "string table")?;
    parse_names(image, strings)?;
    let count = symbol_count(image, data, sce)?;
    if count > MAX_SYMBOLS {
        return Err(Error::new(
            &image.file,
            symbol_at,
            "symbol table",
            "symbol limit exceeded",
        ));
    }
    let symbols_data = table(
        image,
        data,
        sce,
        symbol_at,
        (count * SYMBOL_SIZE) as u64,
        "symbol table",
    )?;
    let mut parsed = Vec::with_capacity(count);
    for (index, record) in symbols_data.as_chunks::<SYMBOL_SIZE>().0.iter().enumerate() {
        let at = (index * SYMBOL_SIZE) as u64;
        let name_at = u32::from_le_bytes([record[0], record[1], record[2], record[3]]) as u64;
        let name = bytes::c_string(&image.file, strings, name_at, "symbol name")?;
        parsed.push(Symbol {
            name,
            kind: record[4] & 0x0f,
            section: u16::from_le_bytes([record[6], record[7]]),
            value: u64::from_le_bytes(
                record[8..16]
                    .try_into()
                    .map_err(|_| Error::new(&image.file, at, "symbol value", "truncated value"))?,
            ),
            size: u64::from_le_bytes(
                record[16..24]
                    .try_into()
                    .map_err(|_| Error::new(&image.file, at, "symbol size", "truncated size"))?,
            ),
        });
    }
    image.dynamic.symbols = parsed;
    Ok(())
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

fn symbol_count(image: &ElfImage, data: &[u8], sce: bool) -> Result<usize, Error> {
    if let Some(size) = dynamic::first(image, &[DT_SCE_SYMTABSZ]) {
        if size % SYMBOL_SIZE as u64 != 0 {
            return Err(Error::new(
                &image.file,
                size,
                "symbol table size",
                "misaligned size",
            ));
        }
        return Ok((size / SYMBOL_SIZE as u64) as usize);
    }
    if let Some(hash_at) = dynamic::first(image, &[DT_SCE_HASH, DT_HASH]) {
        return hash::sysv_count(image, data, sce, hash_at);
    }
    if let Some(hash_at) = dynamic::first(image, &[DT_GNU_HASH]) {
        return hash::gnu_count(image, data, hash_at);
    }
    Err(Error::new(
        &image.file,
        0,
        "symbol count",
        "missing hash or SCE symbol-table size",
    ))
}

fn parse_names(image: &mut ElfImage, strings: &[u8]) -> Result<(), Error> {
    let needed: Vec<u64> = dynamic::values(image, &[DT_NEEDED]).collect();
    for offset in needed {
        image
            .dynamic
            .needed
            .push(bytes::c_string(&image.file, strings, offset, "DT_NEEDED")?);
    }
    let tags = [
        DT_SCE_NEEDED_MODULE,
        DT_SCE_MODULE_INFO,
        DT_SCE_EXPORT_LIB,
        DT_SCE_IMPORT_LIB,
        DT_SCE_NEEDED_MODULE_1,
        DT_SCE_MODULE_INFO_1,
        DT_SCE_EXPORT_LIB_1,
        DT_SCE_IMPORT_LIB_1,
    ];
    let names: Vec<u64> = dynamic::values(image, &tags).collect();
    for value in names {
        let offset = value & 0xffff_ffff;
        image.dynamic.module_names.push(bytes::c_string(
            &image.file,
            strings,
            offset,
            "SCE module name",
        )?);
    }
    Ok(())
}
