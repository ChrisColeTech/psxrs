//! The PS4 fake-package service: opens a `.pkg` by its bytes, runs the key chain, decrypts the
//! PFS cache, walks the inner tree, and reports the `Game` and the file list. Reads happen in
//! place; nothing is extracted to disk (docs/01-PLAN.md, slice P4).

use std::fs::File;
use std::path::Path;

use crate::constants::{cnt_ids, limits, pfs, words};
use crate::crypto::xts::Xts;
use crate::formats::{cnt, pfs_tree, pfsc, sfo};
use crate::model::cnt::CntHeader;
use crate::model::error::{Error, Reason};
use crate::model::game::{Console, Game, Layout, SourceKind, SourcePath};
use crate::model::pfs::PfsFile;
use crate::services::{keys_chain, pkg_io, pkg_read};

/// An opened PS4 fake package.
pub struct Pkg4 {
    path: String,
    header: CntHeader,
    game: Game,
    tree: pfs_tree::Tree,
    pfsc_offset: u64,
    sector_map: Vec<u64>,
    xts: Xts,
}

impl Pkg4 {
    /// Opens and fully validates a package: header, entry table, key chain, PFS cache, PFSC and
    /// the inner tree. Every failure names the file, the offset and the field.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let name = path.display().to_string();
        let mut handle =
            File::open(path).map_err(|_| Error::new(&name, 0, "file", Reason::NotASource))?;
        let len = handle
            .metadata()
            .map_err(|_| Error::new(&name, 0, "file", Reason::NotASource))?
            .len();

        let mut header_bytes = vec![0u8; crate::constants::pkg::HEADER_SIZE as usize];
        pkg_io::read_at(&mut handle, &name, 0, &mut header_bytes, "header")?;
        let header = cnt::parse_header(&name, &header_bytes, len)?;

        let table_size = header.entry_count as usize * limits::ENTRY_SIZE_BYTES as usize;
        let table = pkg_io::read_vec(
            &mut handle,
            &name,
            header.entry_table_offset as u64,
            table_size,
            "entry table",
        )?;
        let entries = cnt::parse_entries(
            &name,
            &table,
            header.entry_count,
            header.entry_table_offset as u64,
        )?;

        let xts = keys_chain::derive_keys(&mut handle, &name, &entries, header.pfs_image_offset)?;
        let cache = decrypt_cache(&mut handle, &name, &header, &xts)?;
        let pfsc_offset = pfsc::find(&cache, &name)?;
        let (pfsc_header, sector_map) = pfsc::parse(&cache, pfsc_offset, &name)?;
        let tree = walk_tree(&name, &cache, pfsc_offset, &pfsc_header, &sector_map)?;

        let game = probe_game(&mut handle, &name, &header, &entries, &tree)?;

        Ok(Self {
            path: name,
            header,
            game,
            tree,
            pfsc_offset,
            sector_map,
            xts,
        })
    }

    /// The probed source: console, ids, title, version, icon and layout.
    pub fn game(&self) -> Game {
        self.game.clone()
    }

    /// Every inner file, in dirent order.
    pub fn files(&self) -> &[PfsFile] {
        &self.tree.files
    }

    /// Reads one inner file's bytes by its `/`-separated path.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, Error> {
        let entry = self
            .tree
            .files
            .iter()
            .find(|file| file.path == name)
            .ok_or_else(|| Error::new(&self.path, 0, name, Reason::NotASource))?;
        let inode = &self.tree.inodes[entry.inode as usize];
        let mut handle = File::open(&self.path)
            .map_err(|_| Error::new(&self.path, 0, "file", Reason::NotASource))?;
        let source = pkg_read::Source {
            header: &self.header,
            pfsc_offset: self.pfsc_offset,
            sector_map: &self.sector_map,
            xts: &self.xts,
        };
        pkg_read::read_file(&mut handle, &self.path, &source, inode, name)
    }
}

/// Reads and XTS-decrypts the package's PFS cache: `pfs_cache_size * 2` whole sectors.
fn decrypt_cache(
    handle: &mut File,
    name: &str,
    header: &CntHeader,
    xts: &Xts,
) -> Result<Vec<u8>, Error> {
    let size = header.pfs_cache_size as u64 * pfs::CACHE_SIZE_FACTOR;
    if size == 0 || !size.is_multiple_of(pfs::XTS_SECTOR_SIZE) {
        return Err(Error::new(
            name,
            crate::constants::pkg::OFFSET_PFS_CACHE_SIZE,
            "pfs cache size",
            Reason::FieldOutOfRange,
        ));
    }
    if header.pfs_image_offset + size > header.pkg_size {
        return Err(Error::new(
            name,
            crate::constants::pkg::OFFSET_PFS_IMAGE_OFFSET,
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
fn walk_tree(
    name: &str,
    cache: &[u8],
    pfsc_offset: u64,
    pfsc_header: &crate::model::pfs::PfscHeader,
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
        pfsc::decompress_block(
            cache
                .get(from..to)
                .ok_or_else(|| Error::new(name, offset, "pfsc block", Reason::FieldOutOfRange))?,
            name,
            offset,
        )
    })
}

/// Builds the `Game`: title id from the content id, title and version from `param.sfo`, and the
/// `icon0.png` bytes from their fixed entries.
fn probe_game(
    handle: &mut File,
    name: &str,
    header: &CntHeader,
    entries: &[crate::model::cnt::CntEntry],
    tree: &pfs_tree::Tree,
) -> Result<Game, Error> {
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
            crate::constants::pkg::OFFSET_CONTENT_ID,
            "TITLE_ID",
            Reason::FieldOutOfRange,
        ));
    }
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
    if tree.files.is_empty() {
        return Err(Error::new(
            name,
            0,
            words::FIELD_IMAGE_KEY,
            Reason::NotASource,
        ));
    }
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
