use std::fs;
use std::path::Path;

use crate::{NativePackage, RelinkError};

pub fn publish(output: &Path, package: &NativePackage) -> Result<(), RelinkError> {
    if output.exists() {
        return Err(RelinkError::new(
            output.display().to_string(),
            0,
            "output directory",
            "already exists",
        ));
    }
    let parent = output.parent().ok_or_else(|| {
        RelinkError::new(
            output.display().to_string(),
            0,
            "output parent",
            "not present",
        )
    })?;
    let name = output
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| {
            RelinkError::new(
                output.display().to_string(),
                0,
                "output name",
                "not valid UTF-8",
            )
        })?;
    let stage = parent.join(format!(".{name}.stage-{}", std::process::id()));
    if stage.exists() {
        fs::remove_dir_all(&stage).map_err(|error| io_error(&stage, "stale stage", error))?;
    }
    fs::create_dir(&stage).map_err(|error| io_error(&stage, "create stage", error))?;
    let result = write_files(&stage, package).and_then(|()| {
        fs::rename(&stage, output).map_err(|error| io_error(output, "publish package", error))
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    result
}

fn write_files(stage: &Path, package: &NativePackage) -> Result<(), RelinkError> {
    for file in &package.files {
        let path = stage.join(&file.name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| io_error(parent, "create output parent", error))?;
        }
        fs::write(&path, &file.bytes).map_err(|error| io_error(&path, "write output", error))?;
    }
    Ok(())
}

fn io_error(path: &Path, field: &'static str, error: std::io::Error) -> RelinkError {
    RelinkError::new(path.display().to_string(), 0, field, error.to_string())
}
