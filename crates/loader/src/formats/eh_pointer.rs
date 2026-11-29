use crate::formats::dwarf;
use crate::model::{ElfImage, Error};

pub fn parse(
    image: &ElfImage,
    bytes: &[u8],
    reader: &mut dwarf::Reader<'_>,
    encoding: u8,
    data_base: u64,
    field: &str,
) -> Result<u64, Error> {
    let value = reader.encoded(encoding, data_base, field)?;
    dwarf::resolve_indirect(image, bytes, encoding, value, field)
}
