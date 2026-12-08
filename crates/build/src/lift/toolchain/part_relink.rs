//! Linking a build's `lift-part` DLLs again from kept objects (W-ABI `relink`), after the
//! runtime or the guest space changed, or a chunk was compiled again. A part keeps its chunks
//! (its `.rsp` says how many, in chunk order), its exports (`.def`) and the import libraries;
//! only its code and the runtime linked into it change, so `lift-image.exe` and the other parts
//! import from it as before.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::link_paths::{inputs, plain, relative};
use super::split_link::{CORE, LINK_FLAGS, run};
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
    // The command runs in `dir`, and lld searches no verbatim (`\\?\`) folder: every path is
    // plain and absolute (`plain`).
    let (kept, runtime) = (plain(kept), plain(runtime));
    let mut command = Command::new(clang);
    command
        .current_dir(dir)
        .args(super::FLAGS)
        .arg("-shared")
        .arg(format!("@{name}.rsp"))
        .arg(relative(&plain(dir), &runtime))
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// GTA VI's build 2 (`--outdir` relative): `-L` and the `.def` were read from inside the
    /// package folder and missed every import library. Everything outside `dir` is absolute.
    #[test]
    fn paths_outside_the_folder_are_absolute() {
        let (dir, runtime) = (Path::new("out/pkg"), Path::new("out/pkg/rt.o"));
        let command = super::part_command(Path::new("clang"), dir, "p-00", dir, vec![], runtime);
        let args: Vec<String> = command
            .get_args()
            .map(|a| a.to_string_lossy().into())
            .collect();
        assert!(args.contains(&"rt.o".to_owned()), "{args:?}");
        let at = args.iter().position(|a| a == "-L").expect("-L");
        assert!(Path::new(&args[at + 1]).is_absolute(), "{args:?}");
        assert!(Path::new(&args[at - 1]).is_absolute(), "the .def: {args:?}");
        let elsewhere = Path::new("cache/rt.o");
        let command = super::part_command(Path::new("clang"), dir, "p-00", dir, vec![], elsewhere);
        let runtime = command
            .get_args()
            .nth(super::super::FLAGS.len() + 2)
            .expect("runtime");
        assert!(Path::new(runtime).is_absolute(), "{runtime:?}");
    }

    /// GTA VI's build 4: the stage was `\\?\D:\...` and lld searched `-L \\?\D:\...` in vain.
    // Windows-only until M5a: the `\\?\D:\...` spelling is a Windows path (docs/13 §4.6).
    #[cfg(windows)]
    #[test]
    fn verbatim_folders_reach_the_linker_plain() {
        let dir = Path::new(r"\\?\D:\out\pkg");
        let runtime = Path::new(r"\\?\D:\out\pkg\rt.o");
        let command = super::part_command(Path::new("clang"), dir, "p-00", dir, vec![], runtime);
        let args: Vec<String> = command
            .get_args()
            .map(|a| a.to_string_lossy().into())
            .collect();
        let at = args.iter().position(|a| a == "-L").expect("-L");
        assert_eq!(args[at + 1], r"D:\out\pkg");
        assert_eq!(args[at - 1], r"D:\out\pkg\p-00.def");
        assert!(args.contains(&"rt.o".to_owned()), "{args:?}");
        let unc = super::super::link_paths::plain(Path::new(r"\\?\UNC\host\share\x"));
        assert_eq!(unc, Path::new(r"\\host\share\x"));
    }
}
