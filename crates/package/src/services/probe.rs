//! The source dispatcher (docs/01-PLAN.md, slice PKG5): a source is read by its own bytes,
//! never by name order — the leading magic selects the package reader, and nothing here or in
//! the CLI names a console.

use std::path::Path;

use crate::constants::{limits, magic, pkg};
use crate::formats::cnt;
use crate::model::error::{Error, Reason};
use crate::model::game::Game;
use crate::services::pkg_io;
use crate::services::{folder, keys_chain, pkg_open, pkg4::Pkg4, pkg5::Pkg5, pkg5_open};

/// Probes package or folder metadata through one console-neutral entry point. Package probes read
/// only headers, metadata and icon bytes; they do not open or decode the game image.
pub fn probe(path: &Path) -> Result<Game, Error> {
    if path.is_dir() {
        return folder::probe(path);
    }
    let name = path.display().to_string();
    let mut handle =
        std::fs::File::open(path).map_err(|_| Error::new(&name, 0, "file", Reason::NotASource))?;
    let len = handle
        .metadata()
        .map_err(|_| Error::new(&name, 0, "file", Reason::NotASource))?
        .len();
    let mut leading = [0u8; 4];
    pkg_io::read_at(&mut handle, &name, 0, &mut leading, "magic")?;
    if leading == magic::FIH_MAGIC {
        let (_, embedded) = pkg5_open::read_cnt(&mut handle, &name, len)?;
        return pkg5_open::probe_game(&mut handle, &name, &embedded);
    }
    if leading == magic::TITLE_DATA_MAGIC {
        return probe_pkg4(&mut handle, &name, len);
    }
    Err(Error::new(&name, 0, "magic", Reason::NotASource))
}

fn probe_pkg4(handle: &mut std::fs::File, name: &str, len: u64) -> Result<Game, Error> {
    let header_bytes = pkg_io::read_vec(handle, name, 0, pkg::HEADER_SIZE as usize, "header")?;
    let header = cnt::parse_header(name, &header_bytes, len)?;
    let table_size = header.entry_count as usize * limits::ENTRY_SIZE_BYTES as usize;
    let table = pkg_io::read_vec(
        handle,
        name,
        header.entry_table_offset as u64,
        table_size,
        "entry table",
    )?;
    let entries = cnt::parse_entries(
        name,
        &table,
        header.entry_count,
        header.entry_table_offset as u64,
    )?;
    let _keys = keys_chain::derive_keys(handle, name, &entries, header.pfs_image_offset)?;
    pkg_open::probe_game(handle, name, &header, &entries)
}

/// An opened package of either console, behind one console-neutral interface.
pub enum Opened {
    /// A `\x7FCNT` package (PS4 style), fake or retail (retail refused by the key chain).
    Pkg4(Box<Pkg4>),
    /// A `\x7FFIH` package with its embedded CNT container.
    Pkg5(Box<Pkg5>),
}

impl Opened {
    /// Sniffs the leading magic and opens the matching package.
    pub fn open(path: &Path) -> Result<Opened, Error> {
        let name = path.display().to_string();
        let mut handle = std::fs::File::open(path)
            .map_err(|_| Error::new(&name, 0, "file", Reason::NotASource))?;
        let mut leading = [0u8; 4];
        pkg_io::read_at(&mut handle, &name, 0, &mut leading, "magic")?;
        drop(handle);
        if leading == magic::FIH_MAGIC {
            return Ok(Opened::Pkg5(Box::new(Pkg5::open(path)?)));
        }
        if leading == magic::TITLE_DATA_MAGIC {
            return Ok(Opened::Pkg4(Box::new(Pkg4::open(path)?)));
        }
        Err(Error::new(&name, 0, "magic", Reason::NotASource))
    }

    /// The probed source.
    pub fn game(&self) -> Game {
        match self {
            Opened::Pkg4(package) => package.game(),
            Opened::Pkg5(package) => package.game(),
        }
    }

    /// Every inner file's `/`-separated path, in the tree's own order.
    pub fn file_paths(&self) -> Vec<String> {
        match self {
            Opened::Pkg4(package) => package
                .files()
                .iter()
                .map(|file| file.path.clone())
                .collect(),
            Opened::Pkg5(package) => package
                .files()
                .iter()
                .map(|file| file.path.clone())
                .collect(),
        }
    }

    /// Reads one inner file's bytes by its `/`-separated path.
    pub fn read(&self, inner_path: &str) -> Result<Vec<u8>, Error> {
        match self {
            Opened::Pkg4(package) => package.read(inner_path),
            Opened::Pkg5(package) => package.read(inner_path),
        }
    }
}
