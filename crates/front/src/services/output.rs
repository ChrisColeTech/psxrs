//! Absolute run-relative paths and collision-safe publication for captures and diagnostics.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SERIAL: AtomicU64 = AtomicU64::new(0);

pub fn resolve(root: &Path, requested: &Path) -> Result<PathBuf, String> {
    let path = if requested.is_absolute() {
        requested.to_path_buf()
    } else {
        root.join(requested)
    };
    std::path::absolute(&path).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn unique(root: &Path, prefix: &str, extension: &str) -> PathBuf {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
    root.join(crate::constants::actions::CAPTURE_DIR)
        .join(format!(
            "{prefix}-{time}-{}-{serial}.{extension}",
            std::process::id()
        ))
}

/// Hard-link publication is atomic and refuses an existing destination, including a symlink.
/// Both names are siblings on the same filesystem; errors never truncate an earlier output.
pub fn publish(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or_else(|| {
        format!(
            "{}: {}",
            path.display(),
            crate::constants::actions::NO_PARENT
        )
    })?;
    std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
    let temporary = path.with_extension(format!("{}.{serial}.tmp", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| format!("{}: {error}", temporary.display()))?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::hard_link(&temporary, path)
    })();
    let _ = std::fs::remove_file(&temporary);
    result.map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
#[path = "tests/output.rs"]
mod tests;
