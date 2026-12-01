//! A draw's two programs: read from guest memory, compiled with the draw's user data, and
//! joined into one pipeline's modules. Also the words a draw supplies, followed through the
//! tables user data points to.

use os::GuestAccess;
use shader::{
    CompiledShader, FetchShader, Generation, ShaderBinary, ShaderRegisters, ShaderStage, WordPath,
};

use crate::constants::registers::*;
use crate::formats::spirv;
use crate::model::draw_state::stage_program;
use crate::model::{Error, Registers};
use crate::services::programs;

/// A pointer in a register pair or a table is 48 bits wide.
const POINTER_MASK: u64 = 0xffff_ffff_ffff;
/// The most one guest read for a draw may ask for.
const READ_LIMIT: u64 = 1 << 28;

pub(super) struct Stage {
    pub compiled: CompiledShader,
    pub user_data: Vec<u32>,
    /// The fetch shader a vertex program calls.
    pub fetch: Option<FetchShader>,
    pub spirv: Vec<u32>,
}

pub(super) fn read(memory: &dyn GuestAccess, address: u64, count: u64) -> Result<Vec<u8>, Error> {
    if count > READ_LIMIT {
        return Err(Error::Guest(format!(
            "a draw reads {count:#x} bytes at {address:#x}"
        )));
    }
    let mut bytes = vec![0u8; count as usize];
    memory
        .read(address, &mut bytes)
        .map_err(|error| Error::Guest(error.to_string()))?;
    Ok(bytes)
}

fn read_words(memory: &dyn GuestAccess, address: u64, count: usize) -> Result<Vec<u32>, Error> {
    let bytes = read(memory, address, count as u64 * 4)?;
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

fn compile(binary: &ShaderBinary, hash: u64) -> Result<CompiledShader, Error> {
    shader::compile(binary).map_err(|error| Error::Shader(format!("program {hash:016x}: {error}")))
}

/// Loads and compiles the program bound at `base` (a stage's program registers).
fn stage(
    registers: &Registers,
    (base, kind): (u32, ShaderStage),
    preserves_special_floats: bool,
    memory: &dyn GuestAccess,
) -> Result<Stage, Error> {
    let bound = stage_program(registers, base);
    if bound.address == 0 {
        return Err(Error::Unsupported(format!(
            "a draw without a {kind:?} program"
        )));
    }
    let program = programs::load(bound.address, memory)?;
    let user_data = bound.user_data;
    let mut fetch = None;
    if kind == ShaderStage::Vertex
        && let Some(pair) = programs::fetch_call(&program)?
    {
        let pair = WordPath::user_data(pair);
        let address = pointer(&words_at(&pair, &user_data, memory, 2)?);
        fetch = Some(programs::load_fetch(address, memory)?);
    }
    let input_enable = registers.get(PIXEL_INPUT_ENABLE);
    let mut shader_registers = ShaderRegisters::graphics(user_data.clone(), input_enable);
    shader_registers.preserves_special_floats = Some(preserves_special_floats);
    if let Some(fetch) = &fetch {
        shader_registers.fetch = fetch.attributes.clone();
    }
    // The first pass finds where the program's image descriptors are; the second is given
    // their words, so each image has the shape its descriptor says.
    shader_registers.assume_2d_images = true;
    let mut binary = ShaderBinary {
        generation: Generation::Gfx7,
        stage: kind,
        code: program.code,
        registers: shader_registers,
    };
    let mut compiled = compile(&binary, program.hash)?;
    if !compiled.resources.images.is_empty() {
        binary.registers.assume_2d_images = false;
        for image in &compiled.resources.images {
            let count = if image.short_descriptor { 4 } else { 8 };
            if !image.location.hops.is_empty() {
                let words = words_at(&image.location, &user_data, memory, count)?;
                binary
                    .registers
                    .tables
                    .push((image.location.clone(), words));
            }
        }
        compiled = compile(&binary, program.hash)?;
    }
    let spirv = compiled.spirv.clone();
    Ok(Stage {
        compiled,
        user_data,
        fetch,
        spirv,
    })
}

/// The vertex and pixel stages, their modules fitted to one pipeline: the vertex stage's
/// resources in set 0, the pixel stage's in set 1, and each pixel input at the vertex output
/// the input-control registers route to it. `preserves_special_floats` says whether the device
/// has that property, which the modules are then made to use.
pub(super) fn load(
    registers: &Registers,
    preserves_special_floats: bool,
    memory: &dyn GuestAccess,
) -> Result<[Stage; 2], Error> {
    let enabled = registers.get(SHADER_STAGES);
    if enabled != 0 {
        return Err(Error::Unsupported(format!(
            "shader stages {enabled:#x} (tessellation or geometry)"
        )));
    }
    let load = |place| stage(registers, place, preserves_special_floats, memory);
    let mut vertex = load((VERTEX_PROGRAM, ShaderStage::Vertex))?;
    let mut pixel = load((PIXEL_PROGRAM, ShaderStage::Pixel))?;
    vertex.spirv = spirv::relink(&vertex.spirv, 0, &Some)?;
    let route = |input: u32| {
        let control = registers.get(PIXEL_INPUT_CONTROL_0 + input);
        // Bit 5 asks for a default value and bit 10 for flat shading: neither is built.
        (control & (1 << 5 | 1 << 10) == 0).then_some(control & 0x1f)
    };
    pixel.spirv = spirv::relink(&pixel.spirv, 1, &route)?;
    Ok([vertex, pixel])
}

#[cfg(test)]
#[path = "tests/stages.rs"]
mod tests;
