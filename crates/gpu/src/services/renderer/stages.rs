//! A draw's two programs: their modules, compiled or kept, joined into one pipeline's. Also
//! the words a draw supplies, followed through the tables user data points to.

use std::sync::Arc;

use os::GuestAccess;
use shader::{FetchShader, ShaderStage, UntypedFormat, WordPath};

use super::modules::{Key, Module, Modules};
use crate::constants::registers::*;
use crate::model::draw_state::stage_program;
use crate::model::{Error, Registers};
use crate::services::kept::Shared;
use crate::services::measured;

#[path = "word_path.rs"]
mod words;
use words::pointer;
pub(super) use words::{terminal, words_at};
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
    match count > READ_LIMIT || address.checked_add(count).is_none() {
        true => Err(Error::Guest(format!(
            "a draw reads {count:#x} bytes at {address:#x}"
        ))),
        false => Ok(()),
    }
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
    // The first pass finds where the program's image descriptors and untyped loads' V#s are;
    // the second is given their words, so each image has the shape its descriptor says and
    // each untyped load the format its V# says.
    let key = Key::new(code, modes, &user_data, fetch.as_deref());
    let mut module = modules.module(&key, program.found.hash)?;
    let mut second = None;
    if !module.resources.images.is_empty() {
        let tables =
            module
                .image_reads
                .with(&mut modules.read_scratch, &user_data, memory, |words| {
                    module
                        .resources
                        .images
                        .iter()
                        .filter(|r| !r.location.hops.is_empty())
                        .map(|r| Ok((r.location.clone(), words.next()?.to_vec())))
                        .collect::<Result<Vec<_>, Error>>()
                })?;
        second = Some(key.clone().with_tables(tables));
    }
    if !module.resources.untyped.is_empty() {
        let formats = untyped_formats(&module, modules, &user_data, memory)?;
        second = Some(second.unwrap_or_else(|| key.clone()).with_untyped(formats));
    }
    if let Some(key) = second {
        module = modules.module(&key, program.found.hash)?;
    }
    Ok(Stage {
        module,
        user_data,
        fetch,
    })
}

/// Each untyped format load's format, from word 3 of its V# (`shader::UntypedFormat`). A V#
/// without a rule stops the draw by name.
fn untyped_formats(
    module: &Module,
    modules: &mut Modules,
    user_data: &[u32],
    memory: &dyn GuestAccess,
) -> Result<Vec<UntypedFormat>, Error> {
    let reads = &module.untyped_reads;
    reads.with(&mut modules.read_scratch, user_data, memory, |words| {
        let each = module.resources.untyped.iter().map(|_| {
            let word = words.next()?.get(3).copied().unwrap_or_default();
            UntypedFormat::of_gfx7(word).map_err(|error| Error::Shader(error.to_string()))
        });
        each.collect()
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
