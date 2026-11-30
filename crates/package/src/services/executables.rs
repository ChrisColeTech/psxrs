//! Console-neutral executable discovery over packages and recognized folder layouts.

use std::path::Path;

use crate::formats::overlay::merge;
use crate::formats::selfelf;
use crate::model::{Error, ExecutableFile, ExecutableSource, Layout, Reason, SourceKind};
use crate::services::{Opened, overlay, probe};

const EBOOT: &str = "eboot.bin";
const MODULE_DIR: &str = "sce_module";

/// Opens metadata and normalizes the main executable and bundled modules to plain ELF bytes.
pub fn open(path: &Path) -> Result<ExecutableSource, Error> {
    let game = probe(path)?;
    let mut files = match game.source.kind {
        SourceKind::Folder => read_folder(path, game.layout)?,
        SourceKind::Pkg4 | SourceKind::Pkg5 => {
            // A patch holds only the executables it replaces; the rest are its application's.
            let mut files = Vec::new();
            for layer in overlay::layers(path)? {
                files = merge(files, read_package(&layer)?, |file| &file.path);
            }
            files
        }
    };
    files.sort_by(|left, right| left.path.cmp(&right.path));
    if let Some(at) = files.iter().position(|file| file.is_main) {
        files.swap(0, at);
    } else {
        return Err(Error::new(
            path.display().to_string(),
            0,
            EBOOT,
            Reason::NotASource,
        ));
    }
    Ok(ExecutableSource { game, files })
}

fn read_package(path: &Path) -> Result<Vec<ExecutableFile>, Error> {
    let opened = Opened::open(path)?;
    let mut names: Vec<String> = opened
        .file_paths()
        .into_iter()
        .filter(|name| name == EBOOT || is_module(name))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let bytes = opened.read(&name)?;
            executable(name, bytes)
        })
        .collect()
}

fn read_folder(path: &Path, layout: Layout) -> Result<Vec<ExecutableFile>, Error> {
    let root = match layout {
        Layout::Plain => path.to_path_buf(),
        Layout::Dumped => path.join("source"),
    };
    let mut paths = vec![(EBOOT.to_string(), root.join(EBOOT))];
    let modules = root.join(MODULE_DIR);
    if modules.is_dir() {
        let entries = std::fs::read_dir(&modules).map_err(|_| io_error(&modules, MODULE_DIR))?;
        for entry in entries {
            let entry = entry.map_err(|_| io_error(&modules, MODULE_DIR))?;
            let file = entry.path();
            if file.is_file() && module_extension(&file) {
                let name = entry.file_name().to_string_lossy().replace('\\', "/");
                paths.push((format!("{MODULE_DIR}/{name}"), file));
            }
        }
    }
    paths.sort_by(|left, right| left.0.cmp(&right.0));
    paths
        .into_iter()
        .map(|(name, file)| {
            let bytes = std::fs::read(&file).map_err(|_| io_error(&file, &name))?;
            executable(name, bytes)
        })
        .collect()
}

fn executable(path: String, bytes: Vec<u8>) -> Result<ExecutableFile, Error> {
    let is_main = path == EBOOT;
    let bytes = if selfelf::is_self(&bytes) {
        selfelf::unwrap(&path, &bytes)?
    } else if selfelf::is_elf(&bytes) {
        bytes
    } else {
        return Err(Error::new(path, 0, "executable magic", Reason::NotASource));
    };
    Ok(ExecutableFile {
        path,
        is_main,
        bytes,
    })
}

fn is_module(path: &str) -> bool {
    let Some(name) = path.strip_prefix("sce_module/") else {
        return false;
    };
    !name.contains('/') && matches_extension(name)
}

fn module_extension(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(matches_extension)
}

fn matches_extension(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".prx") || lower.ends_with(".sprx")
}

fn io_error(path: &Path, field: &str) -> Error {
    Error::new(path.display().to_string(), 0, field, Reason::NotASource)
}
