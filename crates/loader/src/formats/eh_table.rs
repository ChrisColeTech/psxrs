//! Which `.eh_frame` records belong to functions. A linker that removes a function can leave its
//! record behind with a start of 0. Relative to itself, that becomes the address of the start's own
//! field, so the record's range and its landing pads lie inside the unwind data and look valid
//! (Neptunia x SK: the record at `0x9e3d54` "starts" at `0x9e3d5c`). Two signs say so: the encoded
//! start is 0, and the header's search table, where an unwinder looks, does not list the record.

use std::collections::BTreeMap;

use crate::constants::{DW_EH_PE_DATAREL, DW_EH_PE_PCREL};
use crate::model::{ElfImage, Fde, FdeSigns};

/// Keeps the records that belong to functions, for every user of them, and counts the signs.
/// `table` has the header's (start, record address) pairs, in its order.
pub fn keep_functions(image: &mut ElfImage, table: &[(u64, u64)], data_base: u64) -> FdeSigns {
    let records: BTreeMap<u64, u64> = image
        .fdes
        .iter()
        .map(|fde| (fde.address, fde.start))
        .collect();
    let mut signs = FdeSigns {
        records: image.fdes.len() as u64,
        header_usable: usable(image, table, &records),
        ..FdeSigns::default()
    };
    let listed: BTreeMap<u64, u64> = table.iter().map(|(start, at)| (*at, *start)).collect();
    let mut kept = Vec::with_capacity(image.fdes.len());
    for fde in std::mem::take(&mut image.fdes) {
        let zero = starts_at_zero(image, &fde, data_base);
        let unlisted = listed.get(&fde.address) != Some(&fde.start);
        match (zero, unlisted) {
            (true, true) => signs.zero_and_unlisted += 1,
            (true, false) => signs.zero_only += 1,
            (false, true) => signs.unlisted_only += 1,
            (false, false) => {}
        }
        let removed = if signs.header_usable { unlisted } else { zero };
        if removed {
            signs.removed_lsdas += u64::from(fde.lsda.is_some());
        } else if in_code(image, &fde) {
            kept.push(fde);
        } else {
            signs.outside_code += 1;
        }
    }
    image.fdes = kept;
    signs
}

/// The table is in order, its functions are executable, and each of its rows leads to a record
/// that starts where the row says.
fn usable(image: &ElfImage, table: &[(u64, u64)], records: &BTreeMap<u64, u64>) -> bool {
    !table.is_empty()
        && table.windows(2).all(|rows| rows[0].0 <= rows[1].0)
        && table.iter().all(|(start, at)| {
            records.get(at) == Some(start) && image.executable_segment(*start).is_some()
        })
}

/// Whether the start was 0 before its base was added. It is the record's first field, after the
/// length and the CIE pointer, 4 bytes each.
fn starts_at_zero(image: &ElfImage, fde: &Fde, data_base: u64) -> bool {
    let encoding = image.cies[fde.cie].fde_encoding;
    let zero = match encoding & 0x70 {
        DW_EH_PE_PCREL => fde.address + 8,
        DW_EH_PE_DATAREL => data_base,
        _ => 0,
    };
    fde.start == zero
}

/// The whole function is in one executable segment.
fn in_code(image: &ElfImage, fde: &Fde) -> bool {
    image.executable_segment(fde.start).is_some_and(|segment| {
        let end = segment.address.saturating_add(segment.file_size);
        fde.start
            .checked_add(fde.size)
            .is_some_and(|last| last <= end)
    })
}

#[cfg(test)]
#[path = "tests/eh_table.rs"]
mod tests;
