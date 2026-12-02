//! A draw's two programs: their modules, compiled or kept, joined into one pipeline's. Also
//! the words a draw supplies, followed through the tables user data points to.

use std::sync::Arc;

use os::GuestAccess;
use shader::{FetchShader, ShaderStage, WordPath};

use super::modules::{Key, Module, Modules};
use crate::constants::registers::*;
use crate::model::draw_state::stage_program;
use crate::model::{Error, Registers};
use crate::services::kept::Shared;
use crate::services::measured::{self, Kind};

/// A pointer in a register pair or a table is 48 bits wide.
const POINTER_MASK: u64 = 0xffff_ffff_ffff;
/// The most one guest read for a draw may ask for.
const READ_LIMIT: u64 = 1 << 28;

pub(super) struct Stage {
    pub module: Arc<Module>,
    pub user_data: Vec<u32>,
    /// The fetch shader a vertex program calls.
    pub fetch: Option<Arc<FetchShader>>,
}

pub(super) fn read(memory: &dyn GuestAccess, address: u64, count: u64) -> Result<Vec<u8>, Error> {
    read_into(memory, address, count, &mut |length| vec![0; length])
}

/// As `read`, into a buffer that `buffer` gives with exactly the read's length.
pub(super) fn read_into(
    memory: &dyn GuestAccess,
    address: u64,
    count: u64,
    buffer: &mut dyn FnMut(usize) -> Vec<u8>,
) -> Result<Vec<u8>, Error> {
    within_limit(address, count)?;
    let mut bytes = buffer(count as usize);
    memory
        .read(address, &mut bytes)
        .map_err(|error| Error::Guest(error.to_string()))?;
    Ok(bytes)
}

/// Refuses a read past what one read for a draw may ask for.
pub(super) fn within_limit(address: u64, count: u64) -> Result<(), Error> {
    match count > READ_LIMIT {
        true => Err(Error::Guest(format!(
            "a draw reads {count:#x} bytes at {address:#x}"
        ))),
        false => Ok(()),
    }
}

fn read_words(memory: &dyn GuestAccess, address: u64, count: usize) -> Result<Vec<u32>, Error> {
    let length = count as u64 * 4;
    let bytes = measured::read(Kind::Descriptors, address, length, || {
        read(memory, address, length)
    })?;
    let words = bytes.as_chunks::<4>().0;
    Ok(words.iter().map(|word| u32::from_le_bytes(*word)).collect())
}

fn pointer(words: &[u32]) -> u64 {
    match words {
        [low, high, ..] => (u64::from(*low) | u64::from(*high) << 32) & POINTER_MASK,
        _ => 0,
    }
}

/// The `count` words at `path`: user data itself, or behind the pointers it leads through.
pub(super) fn words_at(
    path: &WordPath,
    user_data: &[u32],
    memory: &dyn GuestAccess,
    count: usize,
) -> Result<Vec<u32>, Error> {
    let start = usize::from(path.register);
    let missing = || Error::Request(format!("{path} is outside the stage's user data"));
    let Some((last, pointers)) = path.hops.split_last() else {
        let words = user_data.get(start..start + count).ok_or_else(missing)?;
        return Ok(words.to_vec());
    };
    let mut address = pointer(user_data.get(start..start + 2).ok_or_else(missing)?);
    for hop in pointers {
        address = pointer(&read_words(memory, address + u64::from(*hop) * 4, 2)?);
    }
    read_words(memory, address + u64::from(*last) * 4, count)
}

/// Loads the program bound at `base` (a stage's program registers) and its module, compiling
/// it when there is none yet.
fn stage(
    registers: &Registers,
    (base, kind): (u32, ShaderStage),
    modules: &mut Modules,
    memory: &dyn GuestAccess,
) -> Result<Stage, Error> {
    let bound = stage_program(registers, base);
    if bound.address == 0 {
        return Err(Error::Unsupported(format!(
            "a draw without a {kind:?} program"
        )));
    }
    let program = modules.program(bound.address, memory)?;
    if kind == ShaderStage::Pixel {
        measured::pixel_program(program.found.hash);
    }
    let user_data = bound.user_data;
    let mut fetch = None;
    if kind == ShaderStage::Vertex
        && let Some(pair) = modules.fetch_pair(&program)?
    {
        let pair = WordPath::user_data(pair);
        let address = pointer(&words_at(&pair, &user_data, memory, 2)?);
        fetch = Some(modules.fetch(address, memory)?);
    }
    let code = (kind == ShaderStage::Vertex, &program.code);
    let input_enable = registers.get(PIXEL_INPUT_ENABLE);
    let modes = (input_enable, modules.preserves_special_floats);
    // The first pass finds where the program's image descriptors are; the second is given
    // their words, so each image has the shape its descriptor says.
    let key = Key::new(code, modes, &user_data, fetch.as_deref());
    let mut module = modules.module(&key, program.found.hash)?;
    if !module.resources.images.is_empty() {
        let mut tables = Vec::new();
        for image in &module.resources.images {
            let count = if image.short_descriptor { 4 } else { 8 };
            if !image.location.hops.is_empty() {
                let words = words_at(&image.location, &user_data, memory, count)?;
                tables.push((image.location.clone(), words));
            }
        }
        module = modules.module(&key.with_tables(tables), program.found.hash)?;
    }
    Ok(Stage {
        module,
        user_data,
        fetch,
    })
}

/// The vertex and pixel stages, their modules fitted to one pipeline: the vertex stage's
/// resources in set 0, the pixel stage's in set 1, and each pixel input at the vertex output
/// the input-control registers route to it.
pub(super) fn load(
    registers: &Registers,
    modules: &mut Modules,
    memory: &dyn GuestAccess,
) -> Result<[(Stage, Shared<u32>); 2], Error> {
    let enabled = registers.get(SHADER_STAGES);
    if enabled != 0 {
        return Err(Error::Unsupported(format!(
            "shader stages {enabled:#x} (tessellation or geometry)"
        )));
    }
    // The draw's first reads: the ones it repeats are counted from here.
    measured::same_draw::draw_begins();
    let mut load = |place| stage(registers, place, modules, memory);
    let vertex = load((VERTEX_PROGRAM, ShaderStage::Vertex))?;
    let pixel = load((PIXEL_PROGRAM, ShaderStage::Pixel))?;
    let vertex_words = modules.link(&vertex.module, 0, &Some)?;
    let route = |input: u32| {
        let control = registers.get(PIXEL_INPUT_CONTROL_0 + input);
        // Bit 5 asks for a default value and bit 10 for flat shading: neither is built.
        (control & (1 << 5 | 1 << 10) == 0).then_some(control & 0x1f)
    };
    let pixel_words = modules.link(&pixel.module, 1, &route)?;
    Ok([(vertex, vertex_words), (pixel, pixel_words)])
}

#[cfg(test)]
#[path = "tests/stages.rs"]
mod tests;
