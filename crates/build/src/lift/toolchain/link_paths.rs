//! Paths as the link commands read them. Each command runs in its own folder (`current_dir`),
//! so a path relative to this process would be read from inside that folder, and lld's library
//! search takes no verbatim (`\\?\`) folder: paths outside the folder are plain and absolute.

use std::path::{Path, PathBuf};

/// `path` absolute and plain: a verbatim one (`\\?\D:\...`, `\\?\UNC\server\...`, as
/// `canonicalize` makes them) loses its prefix, which lld's library search does not take
/// (GTA VI's build 4: `-L \\?\D:\...` found no import library).
pub(super) fn plain(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path,
    }
}

/// `path` as a command run in `root` reads it: relative inside `root`, otherwise plain.
pub(super) fn relative(root: &Path, path: &Path) -> String {
    let kept;
    let path = match path.strip_prefix(root) {
        Ok(inside) => inside,
        Err(_) => {
            kept = plain(path);
            &kept
        }
    };
    path.display().to_string().replace('\\', "/")
}

/// A response file's lines: each object, quoted, as a command run in `root` reads it.
pub(super) fn inputs(root: &Path, objects: &[PathBuf]) -> String {
    objects
        .iter()
        .map(|object| format!("\"{}\"", relative(root, object)))
        .collect::<Vec<_>>()
        .join("\n")
}
