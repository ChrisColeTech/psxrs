use std::path::{Path, PathBuf};
use std::process::Command;

use super::model::LiftError;

pub const FLAGS: [&str; 3] = ["-O2", "-fno-vectorize", "-fno-slp-vectorize"];

pub fn clang() -> Result<PathBuf, LiftError> {
    let root = std::env::var_os("PSXRS_LLVM_MINGW")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw")
        });
    let clang = if root.is_file() {
        root
    } else {
        root.join("bin/clang.exe")
    };
    if !clang.is_file() {
        return Err(LiftError(format!(
            "llvm-mingw clang is missing at {}",
            clang.display()
        )));
    }
    Ok(clang)
}

pub fn identity(clang: &Path) -> Result<String, LiftError> {
    let output = Command::new(clang).arg("--version").output()?;
    if !output.status.success() {
        return Err(LiftError("llvm-mingw clang --version failed".to_owned()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn link(clang: &Path, root: &Path, objects: &[PathBuf]) -> Result<PathBuf, LiftError> {
    let output = root.join("lift-image.exe");
    let response = root.join("objects.rsp");
    let inputs = objects
        .iter()
        .map(|object| {
            object.strip_prefix(root).map_or_else(
                |_| object.display().to_string(),
                |path| path.display().to_string(),
            )
        })
        .map(|path| format!("\"{}\"", path.replace('\\', "/")))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&response, inputs)?;
    let mut command = Command::new(clang);
    command.current_dir(root).args(FLAGS).arg("runner.c");
    let result = command
        .arg("@objects.rsp")
        .args([
            "-Wl,--no-insert-timestamp,--disable-dynamicbase,--image-base,0x180000000",
            "-o",
        ])
        .arg("lift-image.exe")
        .output()?;
    if !result.status.success() {
        return Err(LiftError(format!(
            "lift link failed: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        )));
    }
    Ok(output)
}
