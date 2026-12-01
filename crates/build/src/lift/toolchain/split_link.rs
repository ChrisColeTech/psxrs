//! Linking a lift output as parts (`parts.rs`): import libraries first (every part's exports
//! and the executable's three runtime entry points are known before anything is linked, so
//! the circular references need no second pass), then each `lift-part-NN.dll`, then
//! `lift-image.exe` from the runner and the dispatch table.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::parts::{Part, definition, symbols};
use crate::lift::model::LiftError;

const EXECUTABLE: &str = "lift-image.exe";
const CORE: &str = "lift-core";
/// What the parts call back into the executable for.
const CORE_SYMBOLS: [&str; 4] = [
    "lx_dispatch",
    "lx_host_import",
    "lx_return",
    "lx_trace_instruction",
];
const LINK_FLAGS: &str = "-Wl,--no-insert-timestamp";

pub fn link(clang: &Path, root: &Path, parts: &[Part], table: &Path) -> Result<PathBuf, LiftError> {
    let dlltool = clang.with_file_name("llvm-dlltool.exe");
    if !dlltool.is_file() {
        return Err(LiftError(format!(
            "llvm-dlltool is missing at {}",
            dlltool.display()
        )));
    }
    let core: Vec<String> = CORE_SYMBOLS.iter().map(|name| (*name).to_owned()).collect();
    import_library(&dlltool, root, CORE, EXECUTABLE, true, &core)?;
    for part in parts {
        let file = format!("{}.dll", part.name);
        import_library(&dlltool, root, &part.name, &file, false, &symbols(part))?;
    }
    for part in parts {
        let response = format!("{}.rsp", part.name);
        std::fs::write(root.join(&response), inputs(root, &part.objects))?;
        let mut command = Command::new(clang);
        command
            .current_dir(root)
            .args(super::FLAGS)
            .arg("-shared")
            .arg(format!("@{response}"))
            .arg(format!("{}.def", part.name))
            .arg("-L.")
            .arg(format!("-l{CORE}"));
        for other in parts.iter().filter(|other| other.name != part.name) {
            command.arg(format!("-l{}", other.name));
        }
        command
            .arg(LINK_FLAGS)
            .arg("-o")
            .arg(format!("{}.dll", part.name));
        run(command, &part.name)?;
    }
    let mut command = Command::new(clang);
    command
        .current_dir(root)
        .args(super::FLAGS)
        .arg("runner.c")
        .arg(relative(root, table))
        .arg(format!("{CORE}.def"))
        .arg("-L.");
    for part in parts {
        command.arg(format!("-l{}", part.name));
    }
    command
        .arg(format!(
            "{LINK_FLAGS},--disable-dynamicbase,--image-base,0x180000000"
        ))
        .arg("-o")
        .arg(EXECUTABLE);
    run(command, EXECUTABLE)?;
    Ok(root.join(EXECUTABLE))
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

fn run(mut command: Command, what: &str) -> Result<(), LiftError> {
    let result = command.output()?;
    if result.status.success() {
        return Ok(());
    }
    Err(LiftError(format!(
        "lift link of {what} failed: {}",
        String::from_utf8_lossy(&result.stderr).trim()
    )))
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
        .replace('\\', "/")
}

fn inputs(root: &Path, objects: &[PathBuf]) -> String {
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
