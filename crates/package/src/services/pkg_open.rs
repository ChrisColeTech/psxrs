//! The open pipeline of a PS4 fake package: the decrypted PFS cache, the PFSC search, the tree
//! walk and the `Game` probe. Split from `pkg4` to keep each file one concern.

use std::fs::File;

use crate::constants::{cnt_ids, pfs, pkg};
use crate::crypto::xts::Xts;
use crate::formats::{cnt, pfs_tree, pfsc, sfo};
use crate::model::cnt::{CntEntry, CntHeader};
use crate::model::error::{Error, Reason};
use crate::model::game::{Console, Game, Layout, SourceKind, SourcePath};
use crate::model::pfs::PfscHeader;
use crate::services::pkg_io;

/// Reads and XTS-decrypts the package's PFS cache: `pfs_cache_size * 2` whole sectors.
pub fn decrypt_cache(
    handle: &mut File,
    name: &str,
    header: &CntHeader,
    xts: &Xts,
) -> Result<Vec<u8>, Error> {
    let size = header.pfs_cache_size as u64 * pfs::CACHE_SIZE_FACTOR;
    if size == 0 || !size.is_multiple_of(pfs::XTS_SECTOR_SIZE) {
        return Err(Error::new(
            name,
            pkg::OFFSET_PFS_CACHE_SIZE,
            "pfs cache size",
            Reason::FieldOutOfRange,
        ));
    }
    if header.pfs_image_offset + size > header.pkg_size {
        return Err(Error::new(
            name,
            pkg::OFFSET_PFS_IMAGE_OFFSET,
            "pfs image",
            Reason::FieldOutOfRange,
        ));
    }
    let mut cache = pkg_io::read_vec(
        handle,
        name,
        header.pfs_image_offset,
        size as usize,
        "pfs image",
    )?;
    xts.decrypt_sectors(&mut cache, 0);
    Ok(cache)
}

/// Walks the PFSC tree over the blocks that lie inside the decrypted cache.
pub fn walk_tree(
    name: &str,
    cache: &[u8],
    pfsc_offset: u64,
    pfsc_header: &PfscHeader,
    sector_map: &[u64],
) -> Result<pfs_tree::Tree, Error> {
    let mut blocks = 0u64;
    while ((blocks + 1) as usize) < sector_map.len()
        && pfsc_offset + sector_map[blocks as usize + 1] <= cache.len() as u64
    {
        blocks += 1;
    }
    let declared = pfsc_header.data_length as u64 / pfsc_header.block_size as u64;
    if blocks == 0 || blocks > declared {
        return Err(Error::new(
            name,
            pfsc_offset,
            "pfsc blocks",
            Reason::FieldOutOfRange,
        ));
    }
    pfs_tree::walk(name, blocks, &mut |index| {
        let from = pfsc_offset as usize + sector_map[index as usize] as usize;
        let to = pfsc_offset as usize + sector_map[index as usize + 1] as usize;
        let offset = pfsc_offset + sector_map[index as usize];
        let stored = cache
            .get(from..to)
            .ok_or_else(|| Error::new(name, offset, "pfsc block", Reason::FieldOutOfRange))?;
        pfsc::decompress_block(stored, name, offset)
    })
}

/// Reads and parses the package's `param.sfo` entry; its TITLE_ID must be the content id's.
pub fn read_sfo(
    handle: &mut File,
    name: &str,
    header: &CntHeader,
    entries: &[CntEntry],
) -> Result<sfo::Sfo, Error> {
    let sfo_entry = cnt::entry_by_id(entries, cnt_ids::ENTRY_ID_PARAM_SFO)
        .ok_or_else(|| Error::new(name, 0, "param.sfo", Reason::NotASource))?;
    let sfo_bytes = pkg_io::read_vec(
        handle,
        name,
        sfo_entry.offset as u64,
        sfo_entry.size as usize,
        "param.sfo",
    )?;
    let parsed = sfo::parse(name, sfo_entry.offset as u64, &sfo_bytes)?;
    if parsed.title_id != header.title_id() {
        return Err(Error::new(
            name,
            pkg::OFFSET_CONTENT_ID,
            "TITLE_ID",
            Reason::FieldOutOfRange,
        ));
    }
    Ok(parsed)
}

/// Builds the `Game`: title id from the content id, title and version from `param.sfo`, and the
/// `icon0.png` bytes from their fixed entries.
pub fn probe_game(
    handle: &mut File,
    name: &str,
    header: &CntHeader,
    entries: &[CntEntry],
) -> Result<Game, Error> {
    let parsed = read_sfo(handle, name, header, entries)?;
    let icon = match cnt::entry_by_id(entries, cnt_ids::ENTRY_ID_ICON0) {
        Some(entry) if entry.size > 0 => pkg_io::read_vec(
            handle,
            name,
            entry.offset as u64,
            entry.size as usize,
            "icon0.png",
        )?,
        _ => Vec::new(),
    };
    Ok(Game {
        console: Console::Ps4,
        title_id: header.title_id(),
        title: parsed.title,
        version: parsed.app_ver,
        content_id: header.content_id.iter().map(|b| *b as char).collect(),
        icon_png: icon,
        source: SourcePath {
            kind: SourceKind::Pkg4,
            path: name.to_string(),
        },
        layout: Layout::Plain,
    })
}
