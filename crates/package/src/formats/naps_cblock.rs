//! The 9-byte CblockInfo records of `naps_pkg_layout.dat` (docs/02 section 2.10): the bit
//! unpacking of run-base and data rows, and the structural checks a placement must pass.

use crate::constants::naps;
use crate::model::error::{Error, Reason};
use crate::model::naps::Cblock;

/// Unpacks one 9-byte record. Bit 18 selects the row kind: 0 a data record, 1 a run base.
pub fn decode_cblock(raw: &[u8; naps::CBLOCK_STRIDE]) -> Cblock {
    let mut lo = [0u8; 8];
    lo.copy_from_slice(&raw[0..8]);
    let lo = u64::from_le_bytes(lo);
    let hi = u64::from(raw[8]);
    let offset_mod = (lo & 0x3FFFF) as u32;
    if (lo >> 18) & 1 == 0 {
        Cblock {
            is_run_base: false,
            offset_mod,
            clen_even_minus1: ((lo >> 38) & 0x1FFFF) as u32,
            kde_predictor: ((lo >> 56) & 7) as u8,
            shuffle_idx: ((lo >> 59) & 0xF) as u8,
            start_256k: 0,
        }
    } else {
        Cblock {
            is_run_base: true,
            offset_mod,
            start_256k: (((lo >> 49) & 0x7FFF) as u32) | (((hi & 0x1FF) << 15) as u32),
            ..Cblock::default()
        }
    }
}

/// Reads `count` records from `blob` at `start` and checks that every run base is followed by a
/// data record whose stored position lands inside the `image_size`-byte image. A placement that
/// fails here cannot be the real table.
pub fn read_table(
    blob: &[u8],
    start: usize,
    count: usize,
    image_size: u64,
) -> Result<Vec<Cblock>, Error> {
    let end = start + count * naps::CBLOCK_STRIDE;
    let table = blob.get(start..end).ok_or_else(|| {
        Error::new(
            "naps_pkg_layout.dat",
            start as u64,
            "CblockInfo table",
            Reason::Truncated,
        )
    })?;
    let mut records = Vec::with_capacity(count);
    for (index, row) in table
        .as_chunks::<{ naps::CBLOCK_STRIDE }>()
        .0
        .iter()
        .enumerate()
    {
        let mut raw = [0u8; naps::CBLOCK_STRIDE];
        raw.copy_from_slice(row);
        records.push(decode_cblock(&raw));
        let _ = index;
    }
    for (index, record) in records.iter().enumerate() {
        if !record.is_run_base {
            continue;
        }
        let next = records.get(index + 1);
        let valid = match next {
            Some(follow) => !follow.is_run_base && record.run_on_disk(follow) < image_size,
            None => false,
        };
        if !valid {
            return Err(Error::new(
                "naps_pkg_layout.dat",
                (start + index * naps::CBLOCK_STRIDE) as u64,
                "run base",
                Reason::FieldOutOfRange,
            ));
        }
    }
    Ok(records)
}
