//! Frame description entry and LSDA pointer parsing.

use crate::constants::DW_EH_PE_OMIT;
use crate::formats::{dwarf, eh_pointer, lsda};
use crate::model::{ElfImage, Error, Fde};

pub fn parse(
    image: &ElfImage,
    bytes: &[u8],
    data: &[u8],
    record_at: u64,
    at: u64,
    data_base: u64,
    cie_index: usize,
) -> Result<Fde, Error> {
    let cie = &image.cies[cie_index];
    let mut reader = dwarf::Reader::new(&image.file, data, at);
    let start = eh_pointer::parse(
        image,
        bytes,
        &mut reader,
        cie.fde_encoding,
        data_base,
        "FDE start",
    )?;
    let size = reader.encoded(cie.fde_encoding & 0x0f, data_base, "FDE range")?;
    let mut lsda_address = None;
    if cie.augmentation.starts_with('z') {
        let length = usize::try_from(reader.uleb("FDE augmentation length")?)
            .map_err(|_| reader.error("FDE augmentation length", "length does not fit host"))?;
        let end = reader
            .cursor
            .checked_add(length)
            .filter(|end| *end <= data.len())
            .ok_or_else(|| reader.error("FDE augmentation", "data leaves FDE"))?;
        if let Some(encoding) = cie
            .lsda_encoding
            .filter(|encoding| *encoding != DW_EH_PE_OMIT)
        {
            let from = reader.cursor;
            let address =
                eh_pointer::parse(image, bytes, &mut reader, encoding, data_base, "FDE LSDA")?;
            // A stored 0 means that the function has no LSDA: no base is added to it.
            let stored = &data[from..reader.cursor];
            lsda_address = stored.iter().any(|&byte| byte != 0).then_some(address);
        }
        if reader.cursor != end {
            return Err(reader.error("FDE augmentation", "augmentation length mismatch"));
        }
    }
    let parsed = lsda_address
        .map(|address| lsda::parse(image, bytes, address, start))
        .transpose()?;
    Ok(Fde {
        address: record_at,
        cie: cie_index,
        start,
        size,
        lsda_address,
        lsda: parsed,
    })
}
