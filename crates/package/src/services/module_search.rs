//! Finds the modules a title loads while it runs. They can be anywhere in its files under any
//! name, so each file's first bytes are read, except in the folders of `module::SYSTEM_DIRS`.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::constants::{module, pfs};
use crate::formats::module_header;
use crate::model::{Error, Reason};
use crate::services::{Opened, pkg_read};

/// Whether the package's file at `name` is one of the title's own modules.
pub fn in_package(opened: &Opened, name: &str) -> Result<bool, Error> {
    if system(name) {
        return Ok(false);
    }
    decide(name, &opened.prefix(name)?)
}

/// Every file below `root` that `skip` does not name, as its `/`-separated path and where it is.
pub fn files_below(
    root: &Path,
    skip: &dyn Fn(&str) -> bool,
) -> Result<Vec<(String, PathBuf)>, Error> {
    let mut found = Vec::new();
    let mut folders = vec![(String::new(), root.to_path_buf())];
    while let Some((prefix, folder)) = folders.pop() {
        let entries = std::fs::read_dir(&folder).map_err(|_| unreadable(&folder))?;
        for entry in entries {
            let entry = entry.map_err(|_| unreadable(&folder))?;
            // A link is neither, so a link to a folder above cannot make this go on for ever.
            let kind = entry.file_type().map_err(|_| unreadable(&entry.path()))?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if kind.is_dir() {
                folders.push((format!("{name}/"), entry.path()));
            } else if kind.is_file() && !system(&name) && !skip(&name) {
                found.push((name, entry.path()));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Whether the host file, which the title sees as `name`, is a module.
pub fn in_folder(name: &str, file: &Path) -> Result<bool, Error> {
    let mut prefix = Vec::new();
    File::open(file)
        .and_then(|open| {
            open.take(module::PREFIX_BYTES as u64)
                .read_to_end(&mut prefix)
        })
        .map_err(|_| unreadable(file))?;
    decide(name, &prefix)
}

fn system(name: &str) -> bool {
    module::SYSTEM_DIRS
        .iter()
        .any(|folder| name.starts_with(folder))
}

fn decide(name: &str, prefix: &[u8]) -> Result<bool, Error> {
    match module_header::is_module(prefix) {
        Some(found) => Ok(found),
        // A whole file that is too short for its header is not a module.
        None if prefix.len() < module::PREFIX_BYTES => Ok(false),
        None => Err(Error::new(
            name,
            0x18,
            "SELF entry count",
            Reason::FieldOutOfRange,
        )),
    }
}

fn unreadable(path: &Path) -> Error {
    Error::new(
        path.display().to_string(),
        0,
        "module search",
        Reason::NotASource,
    )
}

impl Opened {
    /// The first bytes of an inner file: `module::PREFIX_BYTES`, or all of a shorter file.
    fn prefix(&self, name: &str) -> Result<Vec<u8>, Error> {
        match self {
            Opened::Pkg4(package) => {
                let missing = || Error::new(package.path(), 0, name, Reason::NotASource);
                let inode = package.inode(name)?.ok_or_else(missing)?;
                let source = package.source();
                pkg_read::check(package.path(), &source, &inode, name)?;
                let size = u64::try_from(inode.size).unwrap_or(0).min(pfs::BLOCK_SIZE);
                if size == 0 {
                    return Ok(Vec::new());
                }
                let mut handle = package.handle()?;
                let mut block =
                    pkg_read::read_block(&mut handle, package.path(), &source, &inode, 0, name)?;
                block.truncate(module::PREFIX_BYTES.min(size as usize));
                Ok(block)
            }
            Opened::Pkg5(package) => {
                let missing = || Error::new(package.path(), 0, name, Reason::NotASource);
                let found = package.files().iter().find(|file| file.path == name);
                let size = found.ok_or_else(missing)?.size;
                let mut prefix = vec![0; size.min(module::PREFIX_BYTES as u64) as usize];
                if !prefix.is_empty() {
                    package.read_inner_range(name, 0, &mut prefix, 1)?;
                }
                Ok(prefix)
            }
        }
    }
}
