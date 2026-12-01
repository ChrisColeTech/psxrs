//! A local copy of the distinct programs found in the dumps, so a rerun does not read tens of
//! gigabytes again. `PSXRS_SHADER_CACHE` names the file; it holds game code, lives outside the
//! repository (or under `target/`) and is never committed. Delete it when the dumps change.

use std::path::PathBuf;

use shader::EmbeddedProgram;

pub struct Cached {
    pub name: String,
    pub program: EmbeddedProgram,
    pub code: Vec<u8>,
}

pub fn path() -> Option<PathBuf> {
    std::env::var_os("PSXRS_SHADER_CACHE").map(PathBuf::from)
}

fn take<'a>(bytes: &mut &'a [u8], count: usize) -> &'a [u8] {
    let (head, tail) = bytes.split_at(count);
    *bytes = tail;
    head
}

fn number(bytes: &mut &[u8]) -> u64 {
    u64::from_le_bytes(take(bytes, 8).try_into().expect("eight bytes"))
}

/// The cached programs, or `None` when no cache file is named or it does not exist yet.
pub fn load() -> Option<Vec<Cached>> {
    let stored = std::fs::read(path()?).ok()?;
    let mut bytes = stored.as_slice();
    let mut programs = Vec::new();
    while !bytes.is_empty() {
        let name_bytes = number(&mut bytes) as usize;
        let name = String::from_utf8_lossy(take(&mut bytes, name_bytes)).into_owned();
        let kind = number(&mut bytes) as u8;
        let hash = number(&mut bytes);
        let crc32 = number(&mut bytes) as u32;
        let code_bytes = number(&mut bytes) as usize;
        let code = take(&mut bytes, code_bytes).to_vec();
        let program = EmbeddedProgram {
            info_offset: 0,
            code_offset: Some(0),
            code_bytes,
            kind,
            version: 0,
            hash,
            crc32,
        };
        programs.push(Cached {
            name,
            program,
            code,
        });
    }
    Some(programs)
}

pub fn store(programs: &[Cached]) {
    let Some(path) = path() else {
        return;
    };
    let mut out = Vec::new();
    for cached in programs {
        let program = &cached.program;
        out.extend_from_slice(&(cached.name.len() as u64).to_le_bytes());
        out.extend_from_slice(cached.name.as_bytes());
        for field in [
            u64::from(program.kind),
            program.hash,
            u64::from(program.crc32),
            program.code_bytes as u64,
        ] {
            out.extend_from_slice(&field.to_le_bytes());
        }
        out.extend_from_slice(&cached.code);
    }
    std::fs::write(path, out).expect("write the program cache");
}
