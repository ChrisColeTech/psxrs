//! Walks a dumps folder: every file of every title, and every file inside every `.pkg`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use shader::{
    Class, EmbeddedProgram, FetchAttribute, Generation, Instruction, Operand, ShaderBinary,
    ShaderRegisters, ShaderStage, disassemble, find_programs,
};

use super::program_cache::{self, Cached};

use package::services::probe::Opened;

/// Inner package files larger than this are skipped and listed, not read into memory.
const INNER_FILE_LIMIT: u64 = 6 << 30;

/// The title folders under the folder `PSXRS_SHADER_CENSUS` names, or `None` when it is unset.
pub fn titles() -> Option<Vec<PathBuf>> {
    let root = std::env::var_os("PSXRS_SHADER_CENSUS")?;
    let mut titles: Vec<PathBuf> = std::fs::read_dir(&root)
        .expect("PSXRS_SHADER_CENSUS names a readable folder")
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.is_dir())
        .collect();
    titles.sort();
    Some(titles)
}

fn package(path: &Path, skipped: &mut Vec<String>, visit: &mut dyn FnMut(&str, &[u8])) {
    let opened = match Opened::open(path) {
        Ok(opened) => opened,
        Err(error) => {
            skipped.push(format!("{}: {error}", path.display()));
            return;
        }
    };
    let Opened::Pkg4(package) = &opened else {
        skipped.push(format!("{}: not a PS4 package", path.display()));
        return;
    };
    for file in package.files() {
        let name = format!("{}!{}", path.display(), file.path);
        if file.size.cast_unsigned() > INNER_FILE_LIMIT {
            skipped.push(format!("{name}: {} bytes", file.size));
            continue;
        }
        match opened.read(&file.path) {
            Ok(bytes) => visit(&name, &bytes),
            Err(error) => skipped.push(format!("{name}: {error}")),
        }
    }
}

/// The record's type field: 0 pixel, 1 vertex, 4 compute (docs/waves/X7.md census).
pub fn stage(kind: u8) -> Option<ShaderStage> {
    match kind {
        0 => Some(ShaderStage::Pixel),
        1 => Some(ShaderStage::Vertex),
        4 => Some(ShaderStage::Compute),
        _ => None,
    }
}

pub const ASSUMPTION: &str = "assumed registers: zero user-data words, sixteen of them unless a \
    pixel program moves an SGPR into m0 (that SGPR is the primitive mask, the first one after \
    the user data); SPI_PS_INPUT_ENA = perspective center, then the position x, y, z, w \
    floats (v0-v5); every image is 2D, or layers (an array, a cube's faces) where the \
    instruction has da or its third coordinate is a v_cubeid_f32 result; a fetch shader leaves \
    attribute k in v[4+4k .. 7+4k], sixteen attributes";

const FETCH_ATTRIBUTES: u8 = 16;

/// `SPI_PS_INPUT_ENA`: bit 1 (perspective center) and bits 8-11 (position as floats).
const PS_INPUTS: u32 = 0x0f02;

/// The number of user-data SGPRs a pixel program shows: the hardware loads the primitive mask
/// into the SGPR after them, and the program moves it into `m0` before interpolating.
fn user_sgprs(code: &[u8]) -> usize {
    let instructions = disassemble(Generation::Gfx7, code).unwrap_or_default();
    instructions
        .iter()
        .find_map(|instruction| match instruction {
            Instruction {
                class: Class::Sop1,
                destination: Operand::M0,
                sources: [Operand::Sgpr(register), ..],
                ..
            } => Some(usize::from(*register)),
            _ => None,
        })
        .map_or(16, |register| register.min(16))
}

/// A program with the registers the offline runs assume (`ASSUMPTION`).
pub fn assumed(stage: ShaderStage, code: &[u8]) -> ShaderBinary {
    let user = if stage == ShaderStage::Pixel {
        user_sgprs(code)
    } else {
        16
    };
    let mut registers = ShaderRegisters::graphics(vec![0; user], PS_INPUTS);
    registers.assume_2d_images = true;
    // What a draw says on a device that has the mode.
    if std::env::var_os("PSXRS_PRESERVES_FLOATS").is_some() {
        registers.preserves_special_floats = Some(true);
    }
    registers.fetch = (0..FETCH_ATTRIBUTES)
        .map(|index| FetchAttribute {
            register: 4 + 4 * index,
            components: 4,
            table_register: 2,
            table_dword: 4 * u32::from(index),
            index_register: 0,
            offset: 0,
        })
        .collect();
    ShaderBinary {
        generation: Generation::Gfx7,
        stage,
        code: code.to_vec(),
        registers,
    }
}

/// Calls `visit` once per distinct program (by hash, CRC and length) found under the dumps
/// folder, with the file it was first seen in and its code. Does nothing when the folder is
/// not named.
pub fn distinct_programs(visit: &mut dyn FnMut(&str, &EmbeddedProgram, &[u8])) {
    let Some(titles) = titles() else {
        return;
    };
    let programs = program_cache::load().unwrap_or_else(|| {
        let mut found = Vec::new();
        let mut seen = BTreeSet::new();
        let mut skipped = Vec::new();
        for title in &titles {
            walk(title, &mut skipped, &mut |name, bytes| {
                for program in find_programs(bytes) {
                    let Some(start) = program.code_offset else {
                        continue;
                    };
                    if seen.insert((program.hash, program.crc32, program.code_bytes)) {
                        let code = bytes[start..start + program.code_bytes].to_vec();
                        let name = name.to_owned();
                        found.push(Cached {
                            name,
                            program,
                            code,
                        });
                    }
                }
            });
        }
        program_cache::store(&found);
        found
    });
    for cached in &programs {
        visit(&cached.name, &cached.program, &cached.code);
    }
}

/// Calls `visit` with the name and bytes of every file under `directory`, in path order.
/// What could not be read is appended to `skipped` with the reason.
pub fn walk(directory: &Path, skipped: &mut Vec<String>, visit: &mut dyn FnMut(&str, &[u8])) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
        .expect("readable directory")
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk(&path, skipped, visit);
        } else if path.extension().is_some_and(|extension| extension == "pkg") {
            package(&path, skipped, visit);
        } else {
            let bytes = std::fs::read(&path).expect("readable file");
            visit(&path.display().to_string(), &bytes);
        }
    }
}
