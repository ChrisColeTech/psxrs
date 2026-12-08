//! Console-neutral executable discovery over packages and recognized folder layouts.

use std::collections::BTreeSet;
use std::path::Path;

use crate::formats::{overlay as overlay_paths, selfelf};
use crate::model::{Error, ExecutableFile, ExecutableSource, Layout, Reason, SourceKind};
use crate::services::{Opened, module_search, overlay, probe};

const EBOOT: &str = "eboot.bin";
const MODULE_DIR: &str = "sce_module";

/// Opens metadata and normalizes the main executable and the title's modules to plain ELF bytes:
/// the main executable, the modules in `sce_module`, then the late ones, each in path order.
pub fn open(path: &Path) -> Result<ExecutableSource, Error> {
    let game = probe(path)?;
    let mut files = match game.source.kind {
        SourceKind::Folder => {
            // A folder patch's file hides its application's at the same path, as in a package
            // (docs/13 §6.3): the patch layer is read first, and its paths are held.
            let mut files = Vec::new();
            let mut held = BTreeSet::new();
            for layer in overlay::layers(path)? {
                files.extend(read_folder(&layer, game.layout, &mut held)?);
            }
            files
        }
        SourceKind::Pkg4 | SourceKind::Pkg5 => {
            // A patch's file hides its application's at the same path, whatever either one is.
            let mut files = Vec::new();
            let mut held = BTreeSet::new();
            for layer in overlay::layers(path)? {
                files.extend(read_package(&layer, &mut held)?);
            }
            files
        }
    };
    files.sort_by(|left, right| (left.late, &left.path).cmp(&(right.late, &right.path)));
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

/// The package's executables at paths not in `held`, which then also holds all of its paths.
fn read_package(path: &Path, held: &mut BTreeSet<String>) -> Result<Vec<ExecutableFile>, Error> {
    let opened = Opened::open(path)?;
    let mut files = Vec::new();
    for name in overlay_paths::uncovered(held, opened.file_paths()) {
        let late = name != EBOOT && !is_module(&name);
        if !late || module_search::in_package(&opened, &name)? {
            let bytes = opened.read(&name)?;
            files.push(executable(name, late, bytes)?);
        }
    }
    Ok(files)
}

fn read_folder(
    path: &Path,
    layout: Layout,
    held: &mut BTreeSet<String>,
) -> Result<Vec<ExecutableFile>, Error> {
    // A dump tool's `source` has the executables it could read, and `app0` the other files.
    let roots = match layout {
        Layout::Plain => vec![path.to_path_buf()],
        Layout::Dumped => vec![path.join("source"), path.join("app0")],
    };
    let root = &roots[0];
    let mut paths = Vec::new();
    // The main executable and the startup modules are not late; a path an upper layer holds is
    // hidden, so this layer contributes nothing there.
    let mut started = BTreeSet::new();
    if held.insert(EBOOT.to_string()) {
        started.insert(EBOOT.to_string());
        paths.push((EBOOT.to_string(), root.join(EBOOT)));
    }
    let modules = root.join(MODULE_DIR);
    if modules.is_dir() {
        let entries = std::fs::read_dir(&modules).map_err(|_| io_error(&modules, MODULE_DIR))?;
        for entry in entries {
            let entry = entry.map_err(|_| io_error(&modules, MODULE_DIR))?;
            let file = entry.path();
            if file.is_file() && module_extension(&file) {
                let name = entry.file_name().to_string_lossy().replace('\\', "/");
                let name = format!("{MODULE_DIR}/{name}");
                if held.insert(name.clone()) {
                    started.insert(name.clone());
                    paths.push((name, file));
                }
            }
        }
    }
    for root in &roots {
        // As in a package, a file in an earlier layer hides a later layer's at the same path.
        let files = module_search::files_below(root, &|name| held.contains(name))?;
        for (name, file) in files {
            if !is_module(&name) && module_search::in_folder(&name, &file)? {
                paths.push((name.clone(), file));
            }
            held.insert(name);
        }
    }
    paths
        .into_iter()
        .map(|(name, file)| {
            let bytes = std::fs::read(&file).map_err(|_| io_error(&file, &name))?;
            let late = !started.contains(&name);
            executable(name, late, bytes)
        })
        .collect()
}

fn executable(path: String, late: bool, bytes: Vec<u8>) -> Result<ExecutableFile, Error> {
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
        late,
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
