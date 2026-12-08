use std::path::{Path, PathBuf};

use super::model::{LiftError, Manifest};

pub fn stage_runner(stage: &Path) -> Result<PathBuf, LiftError> {
    let source = std::env::current_exe()?;
    let runner = stage.join(crate::constants::host::HEADLESS);
    std::fs::copy(source, &runner)?;
    Ok(runner)
}

pub fn write_manifest(stage: &Path, manifest: &Manifest) -> Result<(), LiftError> {
    let json = serde_json::to_vec_pretty(manifest)
        .map_err(|error| LiftError(format!("manifest serialization failed: {error}")))?;
    std::fs::write(stage.join("manifest.json"), json)?;
    Ok(())
}

pub fn staging(outdir: &Path) -> Result<PathBuf, LiftError> {
    let parent = outdir.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let name = outdir
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| LiftError(format!("invalid output directory {}", outdir.display())))?;
    let path = parent.join(format!(".{name}.psxrs-stage-{}", std::process::id()));
    if path.exists() {
        std::fs::remove_dir_all(&path)?;
    }
    std::fs::create_dir(&path)?;
    Ok(std::fs::canonicalize(path)?)
}

pub fn commit(stage: &Path, outdir: &Path) -> Result<(), LiftError> {
    let backup = outdir.with_extension(format!("psxrs-old-{}", std::process::id()));
    if backup.exists() {
        std::fs::remove_dir_all(&backup)?;
    }
    if outdir.exists() {
        std::fs::rename(outdir, &backup)?;
    }
    if let Err(error) = std::fs::rename(stage, outdir) {
        if backup.exists() {
            let _ = std::fs::rename(&backup, outdir);
        }
        return Err(error.into());
    }
    if backup.exists() {
        std::fs::remove_dir_all(backup)?;
    }
    Ok(())
}
