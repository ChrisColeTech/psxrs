//! Shader programs as a draw finds them in guest memory. A stage's register gives the address
//! of the first instruction; the program's own first instruction says how far away its
//! binary-info record is, and the record gives the code's length and the program's hash. A
//! vertex program that calls a fetch shader names the user-data pair holding its address.
//! Facts: the prologue and the record are `shader::find_programs`' (docs/waves/X7.md); a
//! fetch shader is called with `s_swappc_b64` on the SGPR pair that holds its address
//! (reference-matched: shadPS4Plus `shader_recompiler/frontend/translate/translate.cpp:549-550`,
//! `fetch_shader.cpp:42-46`).

use os::GuestAccess;
use shader::{Generation, Operand};

use crate::model::Error;

/// `s_mov_b32 vcc_hi, literal`: every program's first instruction.
const PROLOGUE: u32 = 0xbeeb_03ff;
/// The binary-info record's size, and the most a program may span before it.
const RECORD_BYTES: usize = 28;
const SPAN_LIMIT: usize = 0x2_0000;
/// A fetch shader is read in pieces of this size until its return is found.
const FETCH_PIECE: usize = 0x100;
const FETCH_LIMIT: usize = 0x1000;
const FETCH_CALL: &str = "s_swappc_b64";

/// A program's code and the hash its binary-info record carries.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuestProgram {
    pub address: u64,
    pub hash: u64,
    pub code: Vec<u8>,
}

/// Counted as program reads for the frame rows (`measured::read_kinds`).
fn read(memory: &dyn GuestAccess, address: u64, count: usize) -> Result<Vec<u8>, Error> {
    use crate::services::measured::read_kinds::{PROGRAMS, counted};
    let mut bytes = vec![0u8; count];
    counted(PROGRAMS, count as u64, || memory.read(address, &mut bytes))
        .map_err(|error| Error::Guest(error.to_string()))?;
    Ok(bytes)
}

fn word(bytes: &[u8], offset: usize) -> u32 {
    let mut word = [0u8; 4];
    word.copy_from_slice(&bytes[offset..offset + 4]);
    u32::from_le_bytes(word)
}

/// Reads the program whose first instruction is at `address`.
pub fn load(address: u64, memory: &dyn GuestAccess) -> Result<GuestProgram, Error> {
    let refuse = |reason: String| {
        Error::Unsupported(format!("the shader program at {address:#x}: {reason}"))
    };
    let head = read(memory, address, 8)?;
    if word(&head, 0) != PROLOGUE {
        let found = word(&head, 0);
        return Err(refuse(format!(
            "its first word is {found:#010x}, not the prologue"
        )));
    }
    let record = (word(&head, 4) as usize + 1) * 8;
    if record > SPAN_LIMIT {
        return Err(refuse(format!(
            "its record would be {record:#x} bytes away"
        )));
    }
    let bytes = read(memory, address, record + RECORD_BYTES)?;
    let found = shader::find_programs(&bytes)
        .into_iter()
        .find(|program| program.info_offset == record && program.code_offset == Some(0))
        .ok_or_else(|| refuse("no binary-info record follows its code".to_owned()))?;
    dump(found.hash, address, &bytes);
    Ok(GuestProgram {
        address,
        hash: found.hash,
        code: bytes[..found.code_bytes].to_vec(),
    })
}

/// With `PSXRS_DIAG_PROGRAM_DUMP` naming a folder, the program's bytes as read (its code and
/// its binary-info record), once per hash and address, so its ISA can be listed offline
/// (`crates/shader/tests/inspect_dumps.rs`).
fn dump(hash: u64, address: u64, bytes: &[u8]) {
    use std::sync::{Mutex, OnceLock};
    // Every program a draw or dispatch reads comes here: the variable is read once.
    static FOLDER: OnceLock<Option<std::ffi::OsString>> = OnceLock::new();
    let name = crate::constants::PROGRAM_DUMP_ENV;
    let Some(folder) = FOLDER.get_or_init(|| std::env::var_os(name)) else {
        return;
    };
    static SEEN: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    let name = format!("{hash:016x}-{address:x}");
    let Ok(mut seen) = SEEN.get_or_init(Default::default).lock() else {
        return;
    };
    if !seen.insert(name.clone()) {
        return;
    }
    let folder = std::path::Path::new(folder);
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(folder.join(format!("{name}.bin")), bytes);
}

/// The user-data register pair a vertex program calls its fetch shader through, if it calls
/// one.
pub fn fetch_call(program: &GuestProgram) -> Result<Option<u8>, Error> {
    let instructions = shader::disassemble(Generation::Gfx7, &program.code)
        .map_err(|error| Error::Shader(format!("program {:016x}: {error}", program.hash)))?;
    let call = instructions
        .iter()
        .find(|instruction| instruction.mnemonic() == FETCH_CALL);
    match call.map(|instruction| instruction.sources[0]) {
        None => Ok(None),
        Some(Operand::Sgpr(register)) => Ok(Some(register)),
        Some(other) => Err(Error::Unsupported(format!(
            "program {:016x} calls its fetch shader through {other:?}",
            program.hash
        ))),
    }
}

/// Reads and parses the fetch shader at `address`.
pub fn load_fetch(address: u64, memory: &dyn GuestAccess) -> Result<shader::FetchShader, Error> {
    let mut code = Vec::new();
    let mut last = String::new();
    while code.len() < FETCH_LIMIT {
        code.extend(read(memory, address + code.len() as u64, FETCH_PIECE)?);
        match shader::parse_fetch_shader(Generation::Gfx7, &code) {
            Ok(fetch) if fetch.code_bytes != 0 => return Ok(fetch),
            Ok(_) => last = "no return was found".to_owned(),
            Err(error) => last = error.to_string(),
        }
    }
    Err(Error::Unsupported(format!(
        "the fetch shader at {address:#x}: {last}"
    )))
}
