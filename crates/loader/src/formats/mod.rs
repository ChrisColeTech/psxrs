pub mod address;
pub mod bytes;
pub mod dynamic;
pub mod eh_frame;
pub mod elf;
pub mod hash;
pub mod relocations;
pub mod symbols;

use crate::model::{ElfImage, Error};

/// Parses and validates one normalized SCE ELF image and all supported metadata tables.
pub fn parse(file: &str, data: &[u8]) -> Result<ElfImage, Error> {
    let mut image = elf::parse(file, data)?;
    dynamic::parse(&mut image, data)?;
    eh_frame::parse(&mut image, data)?;
    Ok(image)
}
