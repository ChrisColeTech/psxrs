//! SCE dynamic library and module identifier maps.

use crate::constants::*;
use crate::formats::{bytes, dynamic};
use crate::model::{ElfImage, Error, SceIdentifier};

pub fn parse(image: &mut ElfImage, strings: &[u8]) -> Result<(), Error> {
    image.dynamic.import_modules = values(
        image,
        strings,
        &[DT_SCE_NEEDED_MODULE, DT_SCE_NEEDED_MODULE_1],
        "SCE import module",
    )?;
    image.dynamic.export_modules = values(
        image,
        strings,
        &[DT_SCE_MODULE_INFO, DT_SCE_MODULE_INFO_1],
        "SCE export module",
    )?;
    image.dynamic.import_libraries = values(
        image,
        strings,
        &[DT_SCE_IMPORT_LIB, DT_SCE_IMPORT_LIB_1],
        "SCE import library",
    )?;
    image.dynamic.export_libraries = values(
        image,
        strings,
        &[DT_SCE_EXPORT_LIB, DT_SCE_EXPORT_LIB_1],
        "SCE export library",
    )?;
    image.dynamic.module_names = image
        .dynamic
        .import_modules
        .iter()
        .chain(&image.dynamic.export_modules)
        .map(|value| value.name.clone())
        .collect();
    Ok(())
}

fn values(
    image: &ElfImage,
    strings: &[u8],
    tags: &[i64],
    field: &'static str,
) -> Result<Vec<SceIdentifier>, Error> {
    let mut output = Vec::<SceIdentifier>::new();
    for value in dynamic::values(image, tags) {
        let id = encode((value >> 48) as u16);
        let name = bytes::c_string(&image.file, strings, value & 0xffff_ffff, field)?;
        if name.is_empty() {
            return Err(Error::new(
                &image.file,
                value & 0xffff_ffff,
                field,
                "empty name",
            ));
        }
        if let Some(previous) = output.iter().find(|entry| entry.id == id) {
            if previous.name != name {
                return Err(Error::new(
                    &image.file,
                    value & 0xffff_ffff,
                    field,
                    format!("identifier {id} maps to both {} and {name}", previous.name),
                ));
            }
        } else {
            output.push(SceIdentifier { id, name });
        }
    }
    Ok(output)
}

fn encode(value: u16) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-";
    let count = if value < 0x40 {
        1
    } else if value < 0x1000 {
        2
    } else {
        3
    };
    (0..count)
        .rev()
        .map(|index| DIGITS[((value >> (index * 6)) & 0x3f) as usize] as char)
        .collect()
}
