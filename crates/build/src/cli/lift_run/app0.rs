//! What `/app0` is served from, for the manifest's `source`: a folder source's host folder
//! layers, uppermost first (a sibling `-patch` folder over its application, docs/13 §6.3),
//! probed by their files (a plain dump's root, or a dump tool's `app0` + `sce_sys` for the
//! metadata `app0` lacks, `os::MetadataMount`), or a package source's packages read in place,
//! uppermost first (a patch, then the application found beside it). A `\x7FFIH` package source
//! is not served yet; its file calls then fail by name.

use std::path::PathBuf;
use std::sync::Arc;

use package::SourceKind;
use package::model::Layout;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum App0 {
    /// Host folders, uppermost first: a folder source, or a patch over its application.
    Folders(Vec<PathBuf>),
    /// Dump tool's folders (`app0`, then the dump's `sce_sys`), uppermost first.
    Dumped(Vec<PathBuf>),
    /// Packages, uppermost first: a patch, then the application found beside it.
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
        (SourceKind::Folder, Layout::Plain) => Some(App0::Folders(layers(&source)?)),
        (SourceKind::Folder, Layout::Dumped) => Some(App0::Dumped(layers(&source)?)),
        (SourceKind::Pkg4, _) => Some(App0::Packages(layers(&source)?)),
        (SourceKind::Pkg5, _) => None,
    })
}

/// The source's layers, uppermost first: `[source]`, or `[patch, base]`.
fn layers(source: &std::path::Path) -> Result<Vec<PathBuf>, String> {
    package::services::layers(source).map_err(|error| error.to_string())
}

/// The VFS over `app0`: every layer is opened and validated here, once.
pub(super) fn vfs(app0: &App0) -> Result<os::Vfs, String> {
    match app0 {
        App0::Folders(paths) => {
            let layers = paths
                .iter()
                .map(|path| Arc::new(os::HostMount::new(path.clone())) as Arc<dyn os::Mount>)
                .collect();
            Ok(os::Vfs::over_host(
                paths.last().cloned().unwrap_or_default(),
                Arc::new(os::LayeredMount::new(layers)),
            ))
        }
        App0::Dumped(dumps) => {
            let mut layers: Vec<Arc<dyn os::Mount>> = Vec::new();
            for dump in dumps {
                layers.push(Arc::new(os::HostMount::new(dump.join("app0"))));
                layers.push(Arc::new(os::MetadataMount::new(dump.clone())));
            }
            Ok(os::Vfs::over_host(
                dumps.first().cloned().unwrap_or_default().join("app0"),
                Arc::new(os::LayeredMount::new(layers)),
            ))
        }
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
