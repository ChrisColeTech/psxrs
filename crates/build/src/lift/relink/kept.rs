//! What a build kept, and whether it can be linked with this program's runner. Nothing is
//! written here.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use relinker::NativeManifest;
use translator::HeaderIndex;

use crate::constants::{compile, relink as words};
use crate::lift::model::{LiftError, Manifest};
use crate::lift::{cache, runner};

/// The kept sources in link order (the chunks, then the dispatch table), each with its object
/// for this compiler, its flags and the header items it uses, when the build kept that object
/// (W-ABI: an object's name is its key, worked out again here). A source without one uses a
/// header item that changed since the build, and is compiled again.
pub fn objects(
    root: &Path,
    manifest: &Manifest,
    native: &NativeManifest,
    identity: &str,
    index: &HeaderIndex,
) -> Result<Vec<(PathBuf, Option<PathBuf>)>, LiftError> {
    let refuse = |reason: &str| Err(LiftError(reason.to_owned()));
    let recorded = manifest.link.as_ref().map(|record| record.code);
    if recorded.unwrap_or(words::UNRECORDED) != words::CODE {
        return refuse(words::CODE_CHANGED);
    }
    if !root.join(compile::FUNCTIONS_HEADER).is_file() {
        return refuse(words::FUNCTIONS_GONE);
    }
    let generated = root.join("generated");
    let mut sources = Vec::new();
    let entries = std::fs::read_dir(&generated).map_err(|error| failed(&generated, &error))?;
    for entry in entries {
        let path = entry.map_err(|error| failed(&generated, &error))?.path();
        if path.extension().is_some_and(|extension| extension == "c") {
            sources.push(path);
        }
    }
    sources.sort();
    let table = generated.join(compile::DISPATCH_TABLE);
    if sources.last() != Some(&table) || sources.len() as u64 != manifest.objects {
        let found = sources.len();
        return Err(LiftError(format!(
            "{} holds {found} sources ending with {:?}, and the build has {} ending with {}",
            generated.display(),
            sources.last().and_then(|path| path.file_name()),
            manifest.objects,
            compile::DISPATCH_TABLE
        )));
    }
    let text = String::from_utf8_lossy(&read(&table)?).into_owned();
    // Only to compare: the kept table, with its functions and its resume points, is what is linked.
    let frame = runner::function_table(&[], &BTreeSet::new(), native);
    if !same_dispatch(&text, &frame) {
        return refuse(words::TABLE_CHANGED);
    }
    let mut objects = Vec::with_capacity(sources.len());
    for source in sources {
        let key = cache::key(&source, identity, index)?;
        let object = root.join("objects").join(format!("{key}.o"));
        let kept = object.metadata().is_ok_and(|object| object.len() > 0);
        objects.push((source, kept.then_some(object)));
    }
    Ok(objects)
}

/// Whether two dispatch tables work the same way: they are equal, `lx_return` included, without
/// the rows for each guest function and each resume point (`{0x`), and they hand the same numbers
/// to `lx_host_import`.
fn same_dispatch(kept: &str, current: &str) -> bool {
    let rows = ["void f_", "{0x"];
    let frame = |text: &str| -> Vec<String> {
        let lines = text.lines().filter(|line| {
            let function = line.starts_with("case 0x") && !line.contains("lx_host_import");
            !function && !rows.iter().any(|row| line.starts_with(row))
        });
        lines.map(str::to_owned).collect()
    };
    frame(kept) == frame(current)
}

pub fn read(path: &Path) -> Result<Vec<u8>, LiftError> {
    std::fs::read(path).map_err(|error| failed(path, &error))
}

pub fn failed(path: &Path, error: &std::io::Error) -> LiftError {
    LiftError(format!("{}: {error}", path.display()))
}
