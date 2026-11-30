//! What `/app0` is served from, for the manifest's `source`: a folder source's host folder,
//! probed by its files (a plain dump's root, or a dump tool's `app0`), or a package source's
//! packages read in place, uppermost first (a patch, then the application found beside it). A
//! `\x7FFIH` package source is not served yet; its file calls then fail by name.

use std::path::PathBuf;
use std::sync::Arc;

use package::SourceKind;
use package::model::Layout;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum App0 {
    Folder(PathBuf),
    Packages(Vec<PathBuf>),
}

/// `/app0`'s backing for the manifest's `source` (none for a build that recorded none).
pub(super) fn root(source: &str) -> Result<Option<App0>, String> {
    if source.is_empty() {
        return Ok(None);
    }
    let source = PathBuf::from(source);
    let game = package::probe(&source).map_err(|error| error.to_string())?;
    Ok(match (game.source.kind, game.layout) {
        (SourceKind::Folder, Layout::Plain) => Some(App0::Folder(source)),
        (SourceKind::Folder, Layout::Dumped) => Some(App0::Folder(source.join("app0"))),
        (SourceKind::Pkg4, _) => Some(App0::Packages(
            package::services::layers(&source).map_err(|error| error.to_string())?,
        )),
        (SourceKind::Pkg5, _) => None,
    })
}

/// The VFS over `app0`: every package layer is opened and validated here, once.
pub(super) fn vfs(app0: &App0) -> Result<os::Vfs, String> {
    match app0 {
        App0::Folder(folder) => Ok(os::Vfs::new(folder.clone())),
        App0::Packages(paths) => {
            let mut layers: Vec<Arc<dyn os::Mount>> = Vec::new();
            for path in paths {
                let mount = os::PackageMount::open(path).map_err(|error| error.to_string())?;
                layers.push(Arc::new(mount));
            }
            Ok(os::Vfs::mounted(Arc::new(os::LayeredMount::new(layers))))
        }
    }
}

#[cfg(test)]
#[path = "tests/app0.rs"]
mod tests;
