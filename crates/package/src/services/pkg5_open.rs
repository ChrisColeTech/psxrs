//! The open pipeline of a PS5 package, part 1 (docs/02 section 2.10): the FIH header and the
//! embedded CNT — header, entry table, `param.json` and the icon. Part 2 (outer PFS and inner
//! image) lives in `pkg5_outer`.

use std::fs::File;

use crate::constants::{cnt_ids, limits, pkg};
use crate::formats::{cnt, cnt_embedded, fih, param_json};
use crate::model::Fih;
use crate::model::cnt::{CntEntry, CntHeader};
use crate::model::error::{Error, Reason};
use crate::model::game::{Console, Game, Layout, SourceKind, SourcePath};
use crate::services::pkg_io;

/// The embedded CNT's parsed pieces and the offset it was read at.
pub struct Cnt {
    pub offset: u64,
    pub header: CntHeader,
    pub entries: Vec<CntEntry>,
}

/// Reads the FIH header, then the CNT header and entry table at the FIH's CNT offset.
pub fn read_cnt(handle: &mut File, name: &str, file_len: u64) -> Result<(Fih, Cnt), Error> {
    let header_bytes = pkg_io::read_vec(
        handle,
        name,
        0,
        crate::constants::fih::HEADER_SIZE as usize,
        "FIH header",
    )?;
    let parsed = fih::parse_header(name, &header_bytes, file_len)?;
    let cnt_bytes = pkg_io::read_vec(
        handle,
        name,
        parsed.cnt_offset,
        CNT_HEADER_BYTES,
        "CNT header",
    )?;
    let cnt_header =
        cnt_embedded::parse_embedded_cnt(name, parsed.cnt_offset, &cnt_bytes, file_len)?;
    let table_size = cnt_header.entry_count as usize * limits::ENTRY_SIZE_BYTES as usize;
    let table_at = parsed.cnt_offset + u64::from(cnt_header.entry_table_offset);
    let table = pkg_io::read_vec(handle, name, table_at, table_size, "CNT entry table")?;
    let entries = cnt::parse_entries(name, &table, cnt_header.entry_count, table_at)?;
    Ok((
        parsed,
        Cnt {
            offset: parsed.cnt_offset,
            header: cnt_header,
            entries,
        },
    ))
}

const CNT_HEADER_BYTES: usize = 0x100;

/// The flag bit marking an encrypted CNT entry (licenses and friends; listed, never read).
pub const ENTRY_ENCRYPTED: u32 = 0x8000_0000;

/// Reads one plaintext CNT entry's bytes, bounds-checked against the container's own extent.
pub fn read_cnt_entry(
    handle: &mut File,
    name: &str,
    cnt: &Cnt,
    id: u32,
    field: &str,
) -> Result<Vec<u8>, Error> {
    let entry = cnt::entry_by_id(&cnt.entries, id)
        .ok_or_else(|| Error::new(name, 0, field, Reason::NotASource))?;
    if entry.flags1 & ENTRY_ENCRYPTED != 0 {
        return Err(Error::new(
            name,
            0,
            field,
            Reason::Unsupported("encrypted CNT entry"),
        ));
    }
    let extent = if cnt.header.body_size > 0 {
        cnt.header.body_offset.saturating_add(cnt.header.body_size)
    } else {
        u64::MAX
    };
    let end = u64::from(entry.offset).saturating_add(u64::from(entry.size));
    if end > extent {
        return Err(Error::new(name, end, field, Reason::FieldOutOfRange));
    }
    pkg_io::read_vec(
        handle,
        name,
        cnt.offset + u64::from(entry.offset),
        entry.size as usize,
        field,
    )
}

/// Builds the `Game`: title id, title, version and content id from `param.json`, the icon from
/// its CNT entry, and the container's content id checked against both.
pub fn probe_game(handle: &mut File, name: &str, cnt: &Cnt) -> Result<Game, Error> {
    let param = read_cnt_entry(
        handle,
        name,
        cnt,
        cnt_ids::ENTRY_ID_PARAM_JSON,
        "param.json",
    )?;
    let parsed = param_json::parse(
        name,
        cnt.offset + entry_offset(cnt, cnt_ids::ENTRY_ID_PARAM_JSON),
        &param,
    )?;
    let expected_title_id = cnt.header.title_id();
    if parsed.title_id != expected_title_id {
        return Err(Error::new(
            name,
            pkg::OFFSET_CONTENT_ID,
            "title id",
            Reason::FieldOutOfRange,
        ));
    }
    let container_id: String = cnt.header.content_id.iter().map(|b| *b as char).collect();
    if parsed.content_id != container_id {
        return Err(Error::new(
            name,
            pkg::OFFSET_CONTENT_ID,
            "content id",
            Reason::FieldOutOfRange,
        ));
    }
    let icon = match cnt::entry_by_id(&cnt.entries, cnt_ids::ENTRY_ID_ICON0) {
        Some(entry) if entry.size > 0 => {
            read_cnt_entry(handle, name, cnt, cnt_ids::ENTRY_ID_ICON0, "icon0.png")?
        }
        _ => Vec::new(),
    };
    Ok(Game {
        console: Console::Ps5,
        title_id: parsed.title_id,
        title: parsed.title,
        version: parsed.version,
        content_id: parsed.content_id,
        icon_png: icon,
        source: SourcePath {
            kind: SourceKind::Pkg5,
            path: name.to_string(),
        },
        layout: Layout::Plain,
    })
}

fn entry_offset(cnt: &Cnt, id: u32) -> u64 {
    cnt::entry_by_id(&cnt.entries, id).map_or(0, |entry| u64::from(entry.offset))
}
