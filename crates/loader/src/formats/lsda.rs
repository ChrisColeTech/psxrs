//! Itanium ABI language-specific data area headers and call-site tables.

use crate::constants::DW_EH_PE_OMIT;
use crate::formats::{address, dwarf, lsda_tables};
use crate::model::{CallSite, ElfImage, Error, Lsda};

pub fn parse(image: &ElfImage, bytes: &[u8], at: u64, function: u64) -> Result<Lsda, Error> {
    let segment = image
        .segments
        .iter()
        .find(|segment| {
            segment.kind == crate::constants::PT_LOAD
                && at >= segment.address
                && at < segment.address.saturating_add(segment.file_size)
        })
        .ok_or_else(|| Error::new(&image.file, at, "LSDA", "address leaves PT_LOAD"))?;
    let available = segment.address + segment.file_size - at;
    let data = address::virtual_bytes(image, bytes, at, available, "LSDA")?;
    let mut reader = dwarf::Reader::new(&image.file, data, at);
    let lp_encoding = reader.byte("LSDA LPStart encoding")?;
    let landing_pad_base = if lp_encoding == DW_EH_PE_OMIT {
        function
    } else {
        let value = reader.encoded(lp_encoding, at, "LSDA LPStart")?;
        dwarf::resolve_indirect(image, bytes, lp_encoding, value, "LSDA LPStart")?
    };
    let type_encoding = reader.byte("LSDA type encoding")?;
    let type_base = if type_encoding == DW_EH_PE_OMIT {
        None
    } else {
        let offset = reader.uleb("LSDA type-table offset")?;
        Some(
            reader
                .base
                .checked_add(reader.cursor as u64)
                .and_then(|value| value.checked_add(offset))
                .ok_or_else(|| reader.error("LSDA type table", "offset overflow"))?,
        )
    };
    let call_encoding = reader.byte("LSDA call-site encoding")?;
    if call_encoding == DW_EH_PE_OMIT || call_encoding & 0xf0 != 0 {
        return Err(reader.error(
            "LSDA call-site encoding",
            format!("unsupported call-site encoding 0x{call_encoding:02x}"),
        ));
    }
    let call_length = usize::try_from(reader.uleb("LSDA call-site length")?)
        .map_err(|_| reader.error("LSDA call-site length", "length does not fit host"))?;
    let call_end = reader
        .cursor
        .checked_add(call_length)
        .ok_or_else(|| reader.error("LSDA call-site table", "size overflow"))?;
    if call_end > data.len() {
        return Err(reader.error("LSDA call-site table", "truncated table"));
    }
    let mut pending = Vec::new();
    while reader.cursor < call_end {
        let start = reader.encoded(call_encoding, at, "LSDA call-site start")?;
        let length = reader.encoded(call_encoding, at, "LSDA call-site length")?;
        let pad = reader.encoded(call_encoding, at, "LSDA landing pad")?;
        let action = reader.uleb("LSDA action offset")?;
        let start = landing_pad_base
            .checked_add(start)
            .ok_or_else(|| reader.error("LSDA call-site start", "address overflow"))?;
        let landing_pad = if pad == 0 {
            None
        } else {
            Some(
                landing_pad_base
                    .checked_add(pad)
                    .ok_or_else(|| reader.error("LSDA landing pad", "address overflow"))?,
            )
        };
        pending.push((start, length, landing_pad, action));
    }
    if reader.cursor != call_end {
        return Err(reader.error("LSDA call-site table", "row crosses table end"));
    }
    let action_limit = type_base.map_or(Ok(data.len()), |base| {
        base.checked_sub(at)
            .and_then(|offset| usize::try_from(offset).ok())
            .ok_or_else(|| reader.error("LSDA type table", "base precedes LSDA"))
    })?;
    if action_limit > data.len() || action_limit < call_end {
        return Err(reader.error("LSDA action table", "invalid table bounds"));
    }
    let (actions, indices) = lsda_tables::actions(&reader, call_end, action_limit, &pending)?;
    let call_sites = pending
        .into_iter()
        .map(|(start, length, landing_pad, action)| CallSite {
            start,
            length,
            landing_pad,
            action: (action != 0).then(|| indices[&(call_end + action as usize - 1)]),
        })
        .collect();
    let max_filter = actions
        .iter()
        .filter_map(|action| usize::try_from(action.filter).ok())
        .max()
        .unwrap_or(0);
    let types = lsda_tables::types(image, bytes, &reader, type_encoding, type_base, max_filter)?;
    Ok(Lsda {
        address: at,
        landing_pad_base,
        call_sites,
        actions,
        types,
    })
}
