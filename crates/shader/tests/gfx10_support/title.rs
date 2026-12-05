//! Reads every PS5 program in an extracted title folder.
//!
//! Two layouts: Tetris Forever's (`eboot.bin`, `.ags` files and `assets/shaders`) and GTA VI's
//! (`source/eboot.bin`, and the programs stored whole in `app0/shaders.rpf`, whose table of
//! contents is encrypted but whose shader objects and code are not).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use shader::{AgcProgram, AgcShader, find_agc_programs, read_agc_effect, read_agc_elf};

const EXECUTABLES: [&str; 2] = ["eboot.bin", "source/eboot.bin"];
const EFFECTS: &str = "assets/shaders";
/// GTA VI's shader archive. Its other archives under 2 GB hold no shader object (checked by
/// their bytes, 2026-12-05); the eight larger ones aren't read.
const ARCHIVE: &str = "app0/shaders.rpf";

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

/// The files with this extension, or none when the directory is absent.
fn files(directory: &Path, extension: &str) -> Vec<PathBuf> {
    if !directory.is_dir() {
        return Vec::new();
    }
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

/// The executable: at the top of the folder (Tetris) or in `source` (GTA VI).
fn executable(folder: &Path) -> PathBuf {
    let mut found = EXECUTABLES.iter().map(|name| folder.join(name));
    found
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("no executable in {}", folder.display()))
}

/// The archive's programs, each distinct one (code and object) once: the archive stores many
/// programs more than once.
fn archived(path: &Path) -> Vec<Named> {
    let (name, bytes) = read(path);
    let found = find_agc_programs(&name, &bytes).unwrap_or_else(|error| panic!("{error}"));
    let mut stages: Vec<u8> = found.unread.iter().map(|(_, stage)| *stage).collect();
    stages.sort_unstable();
    println!(
        "{name}: {} objects, {} of stages not read {stages:?}, {} footers left with them",
        found.programs.len() + found.unread.len(),
        found.unread.len(),
        found.unmatched_footers
    );
    let mut seen: HashMap<(u32, Vec<u8>), Vec<AgcShader>> = HashMap::new();
    let mut programs = Vec::new();
    for program in found.programs {
        let copies = seen
            .entry((program.hash, program.code.clone()))
            .or_default();
        if copies.contains(&program.shader) {
            continue;
        }
        copies.push(program.shader.clone());
        programs.push(Named {
            name: format!("{name}@{:x}", program.object_offset),
            program,
            embedded: false,
        });
    }
    programs
}

/// Every program: the `.ags` files, the effects, the archive's, then the executable's. The
/// source drive can drop out, so the executable must be there before and after.
pub fn programs(folder: &Path) -> Vec<Named> {
    let executable = executable(folder);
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
    let archive = folder.join(ARCHIVE);
    if archive.is_file() {
        programs.extend(archived(&archive));
    }
    let (name, bytes) = read(&executable);
    let found = find_agc_programs(&name, &bytes).unwrap_or_else(|error| panic!("{error}"));
    assert!(found.unread.is_empty(), "{name}: {:?}", found.unread);
    for program in found.programs {
        programs.push(Named {
            name: format!("{name}@{:x}", program.object_offset),
            program,
            embedded: true,
        });
    }
    assert!(executable.is_file(), "{} dropped out", executable.display());
    programs
}
