//! The AGC shader object in guest memory: where its fields are, and its register tables.
//! Pointers are relative to their own field until `sceAgcCreateShader` relocates them.
//! `os` cannot name the `shader` crate (docs/00 section 1), which reads the same object from
//! files: `crates/build/tests/agc_object_layout.rs` checks that the two layouts agree.
//! reference-matched: rps5e `agc/shader.rs:8-60`, AnyPS5 `SceShaders.hpp`.

use crate::gnm_packets::read;
use crate::{Args, RegistryError};

/// `1234`, then the version.
pub(super) const MAGIC: u32 = 0x3433_3231;
pub(super) const VERSION: u32 = 0x18;
pub(super) const USER_DATA: u64 = 0x08;
/// The program's address: 0 until the object is created.
pub(super) const CODE: u64 = 0x10;
pub(super) const CONTEXT: u64 = 0x18;
pub(super) const SHADER: u64 = 0x20;
pub(super) const SPECIALS: u64 = 0x28;
pub(super) const INPUTS: u64 = 0x30;
pub(super) const OUTPUTS: u64 = 0x38;
const STAGE: u64 = 0x5a;
const SHADER_COUNT: u64 = 0x5c;
/// The user-data table starts with this many pointers.
pub(super) const USER_DATA_POINTERS: u64 = 5;

pub(super) fn word(args: &dyn Args, address: u64) -> Result<u32, RegistryError> {
    Ok(read(args, address, 1)?[0])
}

pub(super) fn wide(args: &dyn Args, address: u64) -> Result<u64, RegistryError> {
    let words = read(args, address, 2)?;
    Ok(u64::from(words[0]) | u64::from(words[1]) << 32)
}

fn byte(args: &dyn Args, address: u64) -> Result<u8, RegistryError> {
    let mut bytes = [0];
    args.read_memory(address, &mut bytes)?;
    Ok(bytes[0])
}

/// The object's stage byte.
pub(super) fn stage(args: &dyn Args, object: u64) -> Result<u8, RegistryError> {
    byte(args, object + STAGE)
}

/// Where the shader register table is and its `(register, value)` pairs; empty without one.
pub(super) fn shader_registers(
    args: &dyn Args,
    object: u64,
) -> Result<(u64, Vec<[u32; 2]>), RegistryError> {
    let table = wide(args, object + SHADER)?;
    let count = usize::from(byte(args, object + SHADER_COUNT)?);
    if table == 0 || count == 0 {
        return Ok((table, Vec::new()));
    }
    let words = read(args, table, count * 2)?;
    Ok((table, words.as_chunks::<2>().0.to_vec()))
}
