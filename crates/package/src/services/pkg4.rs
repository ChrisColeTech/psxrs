//! The PS4 fake-package service: opens a `.pkg` by its bytes, runs the key chain, decrypts the
//! PFS cache, walks the inner tree, and reports the `Game` and the file list. Reads happen in
//! place; nothing is extracted to disk (docs/01-PLAN.md, slice P4).

use std::fs::File;
use std::path::Path;

use crate::constants::limits;
use crate::crypto::xts::Xts;
use crate::formats::cnt;
use crate::model::cnt::{CntEntry, CntHeader};
use crate::model::error::{Error, Reason};
use crate::model::game::Game;
use crate::model::pfs::{PfsFile, PfsInode};
use crate::services::{keys_chain, pkg_io, pkg_open, pkg_read};

/// An opened PS4 fake package.
pub struct Pkg4 {
    path: String,
    header: CntHeader,
    entries: Vec<CntEntry>,
    game: Game,
    inodes: Vec<PfsInode>,
    files: Vec<PfsFile>,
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
        let cache = pkg_open::decrypt_cache(&mut handle, &name, &header, &xts)?;
        let pfsc_offset = crate::formats::pfsc::find(&cache, &name)?;
        let (pfsc_header, sector_map) = crate::formats::pfsc::parse(&cache, pfsc_offset, &name)?;
        let tree = pkg_open::walk_tree(&name, &cache, pfsc_offset, &pfsc_header, &sector_map)?;

        let game = pkg_open::probe_game(&mut handle, &name, &header, &entries)?;

        Ok(Self {
            path: name,
            header,
            entries,
            game,
            inodes: tree.inodes,
            files: tree.files,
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
        &self.files
    }

    /// Reads one inner file's bytes by its `/`-separated path.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, Error> {
        let inode = self
            .inode(name)?
            .ok_or_else(|| Error::new(&self.path, 0, name, Reason::NotASource))?;
        let mut handle = self.handle()?;
        pkg_read::read_file(&mut handle, &self.path, &self.source(), &inode, name)
    }

    /// The package's path, as errors name it.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The entry table, for the metadata reader.
    pub(crate) fn entries(&self) -> &[CntEntry] {
        &self.entries
    }

    /// A fresh positional handle on the package file.
    pub(crate) fn handle(&self) -> Result<File, Error> {
        File::open(&self.path).map_err(|_| Error::new(&self.path, 0, "file", Reason::NotASource))
    }

    /// The inode of the inner file at `name`; `None` when the tree holds no such file.
    pub(crate) fn inode(&self, name: &str) -> Result<Option<PfsInode>, Error> {
        let Some(entry) = self.files.iter().find(|file| file.path == name) else {
            return Ok(None);
        };
        self.inodes
            .get(entry.inode as usize)
            .copied()
            .map(Some)
            .ok_or_else(|| Error::new(&self.path, 0, "inode table", Reason::FieldOutOfRange))
    }

    pub(crate) fn source(&self) -> pkg_read::Source<'_> {
        pkg_read::Source {
            header: &self.header,
            pfsc_offset: self.pfsc_offset,
            sector_map: &self.sector_map,
            xts: &self.xts,
        }
    }
}
