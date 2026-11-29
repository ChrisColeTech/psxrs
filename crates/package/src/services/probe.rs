//! The source dispatcher (docs/01-PLAN.md, slice PKG5): a source is read by its own bytes,
//! never by name order — the leading magic selects the package reader, and nothing here or in
//! the CLI names a console.

use std::path::Path;

use crate::constants::magic;
use crate::model::error::{Error, Reason};
use crate::model::game::Game;
use crate::services::pkg_io;
use crate::services::{pkg4::Pkg4, pkg5::Pkg5};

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
