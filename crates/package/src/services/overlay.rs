//! The packages a source is made of, uppermost first. A folder or an application package is its
//! own single layer. A patch package is two: itself, then its application package, found in the
//! same folder by the files' own bytes (a `\x7FCNT` package whose `param.sfo` carries the same
//! title id and an application category), never by file name.

use std::fs::File;
use std::path::{Path, PathBuf};

use crate::constants::{limits, magic, pkg};
use crate::formats::cnt;
use crate::formats::overlay::{self, Identity};
use crate::model::error::{Error, Reason};
use crate::services::{folder, pkg_io, pkg_open};

/// The source's layers, uppermost first: `[source]`, or `[patch, base]`. A folder source layers a
/// sibling `-patch` folder by its own `param.sfo` CATEGORY and title id (docs/13 §6.3); a package
/// patch without its base is refused.
pub fn layers(source: &Path) -> Result<Vec<PathBuf>, Error> {
    if source.is_dir() {
        return folder_layers(source);
    }
    let own = match identity(source)? {
        Some(own) if own.is_patch() => own,
        _ => return Ok(vec![source.to_path_buf()]),
    };
    let name = source.display().to_string();
    let missing = || Error::new(&name, 0, "base package", Reason::MissingBase);
    let folder = source.parent().ok_or_else(missing)?;
    let mut siblings: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_err(|_| missing())?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file() && path != source)
        .collect();
    siblings.sort();
    let mut paths = Vec::new();
    let mut identities = Vec::new();
    for path in siblings {
        if let Some(found) = identity(&path)? {
            paths.push(path);
            identities.push(found);
        }
    }
    let base = overlay::base(&own, &identities).ok_or_else(missing)?;
    Ok(vec![source.to_path_buf(), paths.swap_remove(base)])
}

/// A folder source's layers: `[patch, base]` when a sibling folder is the matching other half
/// (same title id, one `CATEGORY gp` patch and one `CATEGORY gd` application), else `[source]`.
fn folder_layers(source: &Path) -> Result<Vec<PathBuf>, Error> {
    let own = folder::identity(source)?.unwrap_or_else(|| Identity {
        title_id: String::new(),
        category: String::new(),
        version: String::new(),
    });
    if own.title_id.is_empty() {
        return Ok(vec![source.to_path_buf()]);
    }
    let parent = source.parent().ok_or_else(|| {
        Error::new(
            source.display().to_string(),
            0,
            "source folder",
            Reason::MissingBase,
        )
    })?;
    let candidates: Vec<(Identity, PathBuf)> = std::fs::read_dir(parent)
        .map_err(|_| {
            Error::new(
                source.display().to_string(),
                0,
                "source folder",
                Reason::MissingBase,
            )
        })?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir() && path != source)
        .filter_map(|path| match folder::identity(&path) {
            Ok(Some(identity)) => Some((identity, path)),
            _ => None,
        })
        .collect();
    let indexes: Vec<Identity> = candidates
        .iter()
        .map(|(identity, _)| identity.clone())
        .collect();
    if own.is_patch() {
        let base = overlay::base(&own, &indexes).ok_or_else(|| {
            Error::new(
                source.display().to_string(),
                0,
                "base package",
                Reason::MissingBase,
            )
        })?;
        return Ok(vec![source.to_path_buf(), candidates[base].1.clone()]);
    }
    match overlay::patch(&own, &indexes) {
        Some(index) => Ok(vec![candidates[index].1.clone(), source.to_path_buf()]),
        None => Ok(vec![source.to_path_buf()]),
    }
}

/// A PS4 package's identity from its header, entry table and `param.sfo`; `None` for anything
/// that does not start with the package magic (a folder, another console's package, any file).
fn identity(path: &Path) -> Result<Option<Identity>, Error> {
    if !path.is_file() {
        return Ok(None);
    }
    let name = path.display().to_string();
    let mut handle =
        File::open(path).map_err(|_| Error::new(&name, 0, "file", Reason::NotASource))?;
    let len = handle
        .metadata()
        .map_err(|_| Error::new(&name, 0, "file", Reason::NotASource))?
        .len();
    let mut leading = [0u8; 4];
    if len < leading.len() as u64 {
        return Ok(None);
    }
    pkg_io::read_at(&mut handle, &name, 0, &mut leading, "magic")?;
    if leading != magic::TITLE_DATA_MAGIC {
        return Ok(None);
    }
    let header_bytes =
        pkg_io::read_vec(&mut handle, &name, 0, pkg::HEADER_SIZE as usize, "header")?;
    let header = cnt::parse_header(&name, &header_bytes, len)?;
    let table = pkg_io::read_vec(
        &mut handle,
        &name,
        header.entry_table_offset as u64,
        header.entry_count as usize * limits::ENTRY_SIZE_BYTES as usize,
        "entry table",
    )?;
    let entries = cnt::parse_entries(
        &name,
        &table,
        header.entry_count,
        header.entry_table_offset as u64,
    )?;
    let sfo = pkg_open::read_sfo(&mut handle, &name, &header, &entries)?;
    Ok(Some(Identity {
        title_id: sfo.title_id,
        category: sfo.category,
        version: sfo.app_ver,
    }))
}
