//! Standard REL/RELA and SCE relocation tables.

use crate::constants::*;
use crate::formats::{address, dynamic};
use crate::model::{ElfImage, Error, Relocation};

#[derive(Clone, Copy)]
struct Table {
    address: u64,
    size: u64,
    entry_size: usize,
    addend: bool,
    sce: bool,
}

pub fn parse(image: &mut ElfImage, data: &[u8]) -> Result<(), Error> {
    let mut tables = Vec::new();
    add_table(
        image,
        &mut tables,
        &[DT_RELA],
        &[DT_RELASZ],
        dynamic::first(image, &[DT_RELAENT]).unwrap_or(RELA_SIZE as u64),
        true,
        false,
    )?;
    add_table(
        image,
        &mut tables,
        &[DT_REL],
        &[DT_RELSZ],
        dynamic::first(image, &[DT_RELENT]).unwrap_or(REL_SIZE as u64),
        false,
        false,
    )?;
    add_table(
        image,
        &mut tables,
        &[DT_SCE_RELA],
        &[DT_SCE_RELASZ],
        dynamic::first(image, &[DT_SCE_RELAENT]).unwrap_or(RELA_SIZE as u64),
        true,
        true,
    )?;
    add_table(
        image,
        &mut tables,
        &[DT_JMPREL],
        &[DT_PLTRELSZ],
        RELA_SIZE as u64,
        true,
        false,
    )?;
    add_table(
        image,
        &mut tables,
        &[DT_SCE_JMPREL],
        &[DT_SCE_PLTRELSZ],
        RELA_SIZE as u64,
        true,
        true,
    )?;
    let mut parsed = Vec::new();
    for table in tables {
        let bytes = if table.sce {
            address::sce_bytes(image, data, table.address, table.size, "SCE relocations")?
        } else {
            address::virtual_bytes(image, data, table.address, table.size, "relocations")?
        };
        for record in bytes.chunks_exact(table.entry_size) {
            let offset = read_u64(record, 0);
            let info = read_u64(record, 8);
            parsed.push(Relocation {
                offset,
                symbol: (info >> 32) as u32,
                kind: info as u32,
                addend: table.addend.then(|| read_u64(record, 16) as i64),
            });
        }
    }
    parsed.sort_by_key(|relocation| (relocation.offset, relocation.symbol, relocation.kind));
    parsed.dedup();
    image.dynamic.relocations = parsed;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn add_table(
    image: &ElfImage,
    tables: &mut Vec<Table>,
    address_tags: &[i64],
    size_tags: &[i64],
    entry_size: u64,
    addend: bool,
    sce: bool,
) -> Result<(), Error> {
    let address_at = dynamic::first(image, address_tags);
    let size = dynamic::first(image, size_tags);
    let (Some(address_at), Some(size)) = (address_at, size) else {
        if address_at.is_some() || size.is_some() {
            return Err(Error::new(
                &image.file,
                0,
                "relocation table",
                "address and size must both be present",
            ));
        }
        return Ok(());
    };
    let expected = if addend { RELA_SIZE } else { REL_SIZE };
    if entry_size != expected as u64 || size % entry_size != 0 {
        return Err(Error::new(
            &image.file,
            address_at,
            "relocation entry size",
            "invalid table alignment",
        ));
    }
    tables.push(Table {
        address: address_at,
        size,
        entry_size: expected,
        addend,
        sce,
    });
    Ok(())
}

fn read_u64(bytes: &[u8], at: usize) -> u64 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&bytes[at..at + 8]);
    u64::from_le_bytes(raw)
}
