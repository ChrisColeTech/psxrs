//! Reads every PS5 program in an extracted title folder.

use std::path::{Path, PathBuf};

use shader::{AgcProgram, find_agc_programs, read_agc_effect, read_agc_elf};

const EXECUTABLE: &str = "eboot.bin";
const EFFECTS: &str = "assets/shaders";

pub struct Named {
    pub name: String,
    pub program: AgcProgram,
    /// From the executable, not from a shader file.
    pub embedded: bool,
}

/// The folder `PSXRS_GFX10_TITLE` names, or `None` when it is unset.
pub fn folder() -> Option<PathBuf> {
    std::env::var_os("PSXRS_GFX10_TITLE").map(PathBuf::from)
}

fn files(directory: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .collect();
    files.sort();
    files
}

fn read(path: &Path) -> (String, Vec<u8>) {
    let bytes = std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let name = path.file_name().expect("file name").to_string_lossy();
    (name.into_owned(), bytes)
}

/// Every program: the `.ags` files, the effects, then the executable's. The source drive can
/// drop out, so the executable must be there before and after.
pub fn programs(folder: &Path) -> Vec<Named> {
    let executable = folder.join(EXECUTABLE);
    assert!(executable.is_file(), "{} is absent", executable.display());
    let mut programs = Vec::new();
    let mut add = |name: String, program: AgcProgram, embedded: bool| {
        programs.push(Named {
            name,
            program,
            embedded,
        });
    };
    for path in files(folder, "ags") {
        let (name, bytes) = read(&path);
        let program = read_agc_elf(&name, &bytes).unwrap_or_else(|error| panic!("{error}"));
        add(name, program, false);
    }
    for path in files(&folder.join(EFFECTS), "shader") {
        let (name, bytes) = read(&path);
        let effect = read_agc_effect(&name, &bytes).unwrap_or_else(|error| panic!("{error}"));
        add(format!("{name}:vertex"), effect.vertex, false);
        add(format!("{name}:pixel"), effect.pixel, false);
    }
    let (name, bytes) = read(&executable);
    let found = find_agc_programs(&name, &bytes).unwrap_or_else(|error| panic!("{error}"));
    for program in found {
        add(format!("{name}@{:x}", program.object_offset), program, true);
    }
    assert!(executable.is_file(), "{} dropped out", executable.display());
    programs
}
