//! Common information entry augmentation parsing.

use crate::formats::{dwarf, eh_pointer};
use crate::model::{Cie, ElfImage, Error};

pub fn parse(
    image: &ElfImage,
    bytes: &[u8],
    data: &[u8],
    at: u64,
    data_base: u64,
) -> Result<Cie, Error> {
    let mut reader = dwarf::Reader::new(&image.file, data, at);
    let version = reader.byte("CIE version")?;
    if !matches!(version, 1 | 3 | 4) {
        return Err(reader.error("CIE version", format!("unsupported version {version}")));
    }
    let augmentation = c_string(&mut reader, "CIE augmentation")?;
    if version == 4 {
        let address_size = reader.byte("CIE address size")?;
        let segment_size = reader.byte("CIE segment size")?;
        if address_size != 8 || segment_size != 0 {
            return Err(reader.error(
                "CIE address format",
                "expected 8-byte addresses without segment selectors",
            ));
        }
    }
    let code_alignment = reader.uleb("CIE code alignment")?;
    let data_alignment = reader.sleb("CIE data alignment")?;
    let return_register = if version == 1 {
        u64::from(reader.byte("CIE return register")?)
    } else {
        reader.uleb("CIE return register")?
    };
    let mut cie = Cie {
        address: at - 8,
        augmentation: augmentation.clone(),
        code_alignment,
        data_alignment,
        return_register,
        fde_encoding: 0,
        lsda_encoding: None,
        personality: None,
    };
    if let Some(fields) = augmentation.strip_prefix('z') {
        augmentation_fields(image, bytes, data_base, fields, &mut reader, &mut cie)?;
    } else if !augmentation.is_empty() {
        return Err(reader.error(
            "CIE augmentation",
            "augmentation without z length unsupported",
        ));
    }
    Ok(cie)
}

fn augmentation_fields(
    image: &ElfImage,
    bytes: &[u8],
    data_base: u64,
    fields: &str,
    reader: &mut dwarf::Reader<'_>,
    cie: &mut Cie,
) -> Result<(), Error> {
    let length = usize::try_from(reader.uleb("CIE augmentation length")?)
        .map_err(|_| reader.error("CIE augmentation length", "length does not fit host"))?;
    let end = reader
        .cursor
        .checked_add(length)
        .filter(|end| *end <= reader.data.len())
        .ok_or_else(|| reader.error("CIE augmentation", "data leaves CIE"))?;
    for field in fields.chars() {
        match field {
            'R' => cie.fde_encoding = reader.byte("CIE FDE encoding")?,
            'L' => cie.lsda_encoding = Some(reader.byte("CIE LSDA encoding")?),
            'P' => {
                let encoding = reader.byte("CIE personality encoding")?;
                cie.personality = Some(eh_pointer::parse(
                    image,
                    bytes,
                    reader,
                    encoding,
                    data_base,
                    "CIE personality",
                )?);
            }
            'S' => {}
            other => {
                return Err(reader.error(
                    "CIE augmentation",
                    format!("unsupported augmentation '{other}'"),
                ));
            }
        }
    }
    if reader.cursor != end {
        return Err(reader.error("CIE augmentation", "augmentation length mismatch"));
    }
    Ok(())
}

fn c_string(reader: &mut dwarf::Reader<'_>, field: &str) -> Result<String, Error> {
    let start = reader.cursor;
    while reader.byte(field)? != 0 {}
    std::str::from_utf8(&reader.data[start..reader.cursor - 1])
        .map(str::to_owned)
        .map_err(|_| reader.error(field, "non-UTF-8 augmentation"))
}
