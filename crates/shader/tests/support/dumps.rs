//! Walks a dumps folder: every file of every title, and every file inside every `.pkg`.

use std::path::{Path, PathBuf};

use package::services::probe::Opened;

/// Inner package files larger than this are skipped and listed, not read into memory.
const INNER_FILE_LIMIT: u64 = 6 << 30;

/// The title folders under the folder `PSXRS_SHADER_CENSUS` names, or `None` when it is unset.
pub fn titles() -> Option<Vec<PathBuf>> {
    let root = std::env::var_os("PSXRS_SHADER_CENSUS")?;
    let mut titles: Vec<PathBuf> = std::fs::read_dir(&root)
        .expect("PSXRS_SHADER_CENSUS names a readable folder")
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.is_dir())
        .collect();
    titles.sort();
    Some(titles)
}

fn package(path: &Path, skipped: &mut Vec<String>, visit: &mut dyn FnMut(&str, &[u8])) {
    let opened = match Opened::open(path) {
        Ok(opened) => opened,
        Err(error) => {
            skipped.push(format!("{}: {error}", path.display()));
            return;
        }
    };
    let Opened::Pkg4(package) = &opened else {
        skipped.push(format!("{}: not a PS4 package", path.display()));
        return;
    };
    for file in package.files() {
        let name = format!("{}!{}", path.display(), file.path);
        if file.size.cast_unsigned() > INNER_FILE_LIMIT {
            skipped.push(format!("{name}: {} bytes", file.size));
            continue;
        }
        match opened.read(&file.path) {
            Ok(bytes) => visit(&name, &bytes),
            Err(error) => skipped.push(format!("{name}: {error}")),
        }
    }
}

/// Calls `visit` with the name and bytes of every file under `directory`, in path order.
/// What could not be read is appended to `skipped` with the reason.
pub fn walk(directory: &Path, skipped: &mut Vec<String>, visit: &mut dyn FnMut(&str, &[u8])) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
        .expect("readable directory")
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk(&path, skipped, visit);
        } else if path.extension().is_some_and(|extension| extension == "pkg") {
            package(&path, skipped, visit);
        } else {
            let bytes = std::fs::read(&path).expect("readable file");
            visit(&path.display().to_string(), &bytes);
        }
    }
}
