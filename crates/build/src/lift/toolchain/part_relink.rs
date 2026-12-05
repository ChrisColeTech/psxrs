//! Linking a build's `lift-part` DLLs again from kept objects (W-ABI `relink`), after the
//! runtime or the guest space changed, or a chunk was compiled again. A part keeps its chunks
//! (its `.rsp` says how many, in chunk order), its exports (`.def`) and the import libraries;
//! only its code and the runtime linked into it change, so `lift-image.exe` and the other parts
//! import from it as before.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::split_link::{CORE, LINK_FLAGS, inputs, relative, run};
use crate::lift::model::LiftError;

/// The command that links `<name>.dll` in `dir` from `<name>.rsp` there and the runtime, with
/// `<name>.def` and the import libraries from `kept`, importing from every other part.
pub(super) fn part_command(
    clang: &Path,
    dir: &Path,
    name: &str,
    kept: &Path,
    parts: Vec<&str>,
    runtime: &Path,
) -> Command {
    let mut command = Command::new(clang);
    command
        .current_dir(dir)
        .args(super::FLAGS)
        .arg("-shared")
        .arg(format!("@{name}.rsp"))
        .arg(relative(dir, runtime))
        .arg(kept.join(format!("{name}.def")))
        .arg("-L")
        .arg(kept)
        .arg(format!("-l{CORE}"));
    for other in parts.into_iter().filter(|other| *other != name) {
        command.arg(format!("-l{other}"));
    }
    command.arg(LINK_FLAGS).arg("-o").arg(format!("{name}.dll"));
    command
}

/// Links each part of `parts` in `stage` from `chunks` (every chunk object, in chunk order) and
/// the parts' `runtime`, with the `.def` and import libraries kept in `root`.
pub fn parts(
    clang: &Path,
    root: &Path,
    stage: &Path,
    parts: &[String],
    chunks: &[PathBuf],
    runtime: &Path,
) -> Result<(), LiftError> {
    let names: Vec<&str> = parts.iter().map(String::as_str).collect();
    let mut at = 0;
    for name in &names {
        let list = root.join(format!("{name}.rsp"));
        let kept = std::fs::read_to_string(&list)
            .map_err(|error| LiftError(format!("{}: {error}", list.display())))?;
        let count = kept.lines().filter(|line| !line.trim().is_empty()).count();
        let objects = chunks.get(at..at + count).ok_or_else(|| {
            LiftError(format!(
                "{} names objects past the build's {} chunks",
                list.display(),
                chunks.len()
            ))
        })?;
        at += count;
        std::fs::write(stage.join(format!("{name}.rsp")), inputs(stage, objects))?;
        run(
            part_command(clang, stage, name, root, names.clone(), runtime),
            name,
        )?;
    }
    if at != chunks.len() {
        return Err(LiftError(format!(
            "the parts' lists name {at} of the build's {} chunks",
            chunks.len()
        )));
    }
    Ok(())
}
