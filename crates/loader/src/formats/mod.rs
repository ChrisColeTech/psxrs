pub mod address;
pub mod bytes;
pub mod dwarf;
pub mod dynamic;
mod eh_cie;
mod eh_fde;
pub mod eh_frame;
mod eh_pointer;
pub mod eh_ranges;
pub mod elf;
pub mod hash;
mod identifiers;
pub mod lsda;
mod lsda_tables;
pub mod relocations;
pub mod symbols;
pub mod virtual_image;

use crate::model::{ElfImage, Error};

/// Parses and validates one normalized SCE ELF image and all supported metadata tables.
pub fn parse(file: &str, data: &[u8]) -> Result<ElfImage, Error> {
    let mut image = elf::parse(file, data)?;
    dynamic::parse(&mut image, data)?;
    eh_frame::parse(&mut image, data)?;
    Ok(image)
}
