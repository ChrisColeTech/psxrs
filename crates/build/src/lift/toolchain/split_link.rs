//! Linking a lift output as parts (`parts.rs`): import libraries first (every part's exports
//! and the executable's three runtime entry points are known before anything is linked, so
//! the circular references need no second pass), then each `lift-part-NN.dll`, then
//! `lift-image.exe` from the runner and the dispatch table.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::part_relink::part_command;
use super::parts::{Part, definition, symbols};
use crate::constants::relink as words;
use crate::lift::model::LiftError;

const EXECUTABLE: &str = "lift-image.exe";
pub(super) const CORE: &str = "lift-core";
/// What the parts call back into the executable for.
const CORE_SYMBOLS: [&str; 4] = [
    "lx_dispatch",
    "lx_host_import",
    "lx_return",
    "lx_trace_instruction",
];
pub(super) const LINK_FLAGS: &str = "-Wl,--no-insert-timestamp";

/// `runtime` is the runtime object built for parts (`runtime::compile`), linked into each.
pub fn link(
    clang: &Path,
    root: &Path,
    parts: &[Part],
    table: &Path,
    runtime: &Path,
) -> Result<PathBuf, LiftError> {
    let dlltool = clang.with_file_name("llvm-dlltool.exe");
    if !dlltool.is_file() {
        return Err(LiftError(format!(
            "llvm-dlltool is missing at {}",
            dlltool.display()
        )));
    }
    import_library(&dlltool, root, CORE, EXECUTABLE, true, &core())?;
    for part in parts {
        let file = format!("{}.dll", part.name);
        import_library(&dlltool, root, &part.name, &file, false, &symbols(part))?;
    }
    for part in parts {
        let response = format!("{}.rsp", part.name);
        std::fs::write(root.join(&response), inputs(root, &part.objects))?;
        let names = parts.iter().map(|part| part.name.as_str());
        let command = part_command(clang, root, &part.name, root, names.collect(), runtime);
        run(command, &part.name)?;
    }
    let names: Vec<String> = parts.iter().map(|part| part.name.clone()).collect();
    executable(clang, root, &names, table)
}

fn core() -> Vec<String> {
    CORE_SYMBOLS.iter().map(|name| (*name).to_owned()).collect()
}

/// Links `lift-image.exe` in `root` from its `runner.c`, `table`, and the import libraries there.
fn executable(
    clang: &Path,
    root: &Path,
    parts: &[String],
    table: &Path,
) -> Result<PathBuf, LiftError> {
    let mut command = Command::new(clang);
    command
        .current_dir(root)
        .args(super::FLAGS)
        .arg("runner.c")
        .arg(relative(root, table))
        .arg(format!("{CORE}.def"))
        .arg("-L.");
    for part in parts {
        command.arg(format!("-l{part}"));
    }
    command.arg(super::IMAGE_FLAGS).arg("-o").arg(EXECUTABLE);
    run(command, EXECUTABLE)?;
    Ok(root.join(EXECUTABLE))
}

/// The names of the parts that the build in `root` was linked as; none when it is one image. A
/// build whose parts are not whole, or call something else in the executable, is refused.
pub fn kept(root: &Path) -> Result<Vec<String>, LiftError> {
    let mut parts = Vec::new();
    for entry in std::fs::read_dir(root)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        let stem = name.strip_suffix(".dll").or(name.strip_suffix(".def"));
        parts.extend(
            stem.filter(|stem| stem.starts_with("lift-part-"))
                .map(str::to_owned),
        );
    }
    parts.sort();
    parts.dedup();
    let def = root.join(format!("{CORE}.def"));
    if parts.is_empty() && !def.exists() {
        return Ok(parts);
    }
    for part in &parts {
        for file in [
            format!("{part}.dll"),
            format!("{part}.def"),
            format!("lib{part}.a"),
        ] {
            if !root.join(&file).is_file() {
                return Err(LiftError(format!(
                    "{} is missing",
                    root.join(file).display()
                )));
            }
        }
    }
    let kept = std::fs::read_to_string(&def)
        .map_err(|error| LiftError(format!("{}: {error}", def.display())))?;
    if parts.is_empty() || kept != definition(EXECUTABLE, true, &core()) {
        return Err(LiftError(words::PARTS_CHANGED.to_owned()));
    }
    Ok(parts)
}

/// `super::relink` for a build with parts.
pub fn relink(
    clang: &Path,
    root: &Path,
    stage: &Path,
    parts: &[String],
    table: &Path,
) -> Result<PathBuf, LiftError> {
    let libraries = parts.iter().map(|part| format!("lib{part}.a"));
    for file in libraries.chain([format!("{CORE}.def")]) {
        std::fs::copy(root.join(&file), stage.join(&file))?;
    }
    executable(clang, stage, parts, table)
}

/// Writes `<name>.def` and builds `lib<name>.a` from it.
fn import_library(
    dlltool: &Path,
    root: &Path,
    name: &str,
    file: &str,
    executable: bool,
    symbols: &[String],
) -> Result<(), LiftError> {
    let def = format!("{name}.def");
    std::fs::write(root.join(&def), definition(file, executable, symbols))?;
    let mut command = Command::new(dlltool);
    command
        .current_dir(root)
        .args(["-m", "i386:x86-64", "-D", file, "-d", &def, "-l"])
        .arg(format!("lib{name}.a"));
    run(command, &def)
}

pub(super) fn run(mut command: Command, what: &str) -> Result<(), LiftError> {
    let result = command.output()?;
    if result.status.success() {
        return Ok(());
    }
    Err(LiftError(format!(
        "lift link of {what} failed: {}",
        super::failure(&result)
    )))
}

/// `path` as a command run in `root` reads it: relative inside `root`, otherwise absolute (a
/// path relative to this process would be read from inside `root`).
pub(super) fn relative(root: &Path, path: &Path) -> String {
    let kept;
    let path = match path.strip_prefix(root) {
        Ok(inside) => inside,
        Err(_) => {
            kept = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
            &kept
        }
    };
    path.display().to_string().replace('\\', "/")
}

pub(super) fn inputs(root: &Path, objects: &[PathBuf]) -> String {
    objects
        .iter()
        .map(|object| format!("\"{}\"", relative(root, object)))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
#[path = "../tests/dispatch_loop.rs"]
mod dispatch_loop;
#[cfg(test)]
#[path = "../tests/split_link.rs"]
mod tests;
#[cfg(test)]
#[path = "../tests/unwinding/mod.rs"]
mod unwinding;
