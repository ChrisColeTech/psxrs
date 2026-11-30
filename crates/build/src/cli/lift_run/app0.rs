//! The host folder `/app0` is served from: the package's source folder, probed by its files (a
//! plain dump's root, or a dump tool's `app0`). A package-file source is not served yet; its
//! file calls then fail by name.

use std::path::PathBuf;

use package::SourceKind;
use package::model::Layout;

/// `/app0`'s host folder for the manifest's `source` (empty for a build that recorded none).
pub(super) fn root(source: &str) -> Result<Option<PathBuf>, String> {
    if source.is_empty() {
        return Ok(None);
    }
    let source = PathBuf::from(source);
    let game = package::probe(&source).map_err(|error| error.to_string())?;
    if game.source.kind != SourceKind::Folder {
        return Ok(None);
    }
    Ok(Some(match game.layout {
        Layout::Plain => source,
        Layout::Dumped => source.join("app0"),
    }))
}

#[cfg(test)]
#[path = "tests/app0.rs"]
mod tests;
