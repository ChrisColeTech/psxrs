//! A draw's two programs: their modules, compiled or kept, joined into one pipeline's. Also
//! the words a draw supplies, followed through the tables user data points to.

use std::sync::Arc;

use os::GuestAccess;
use shader::{FetchShader, ShaderStage, WordPath};

use super::modules::{Key, Module, Modules};
use crate::constants::{KEPT_MODULES, registers::*};
use crate::model::draw_state::stage_program;
use crate::model::{Error, Registers};
use crate::services::kept::Shared;
use crate::services::measured;

#[path = "stage_second.rs"]
mod second;
#[path = "word_path.rs"]
mod words;
pub(super) use second::Second;
use second::{image_tables, untyped_formats};
use words::pointer;
pub(super) use words::{terminal, words_at};

#[path = "pixel_inputs.rs"]
mod pixel_inputs;
/// The most one guest read for a draw may ask for.
const READ_LIMIT: u64 = 1 << 28;

pub(super) struct Stage {
    pub module: Arc<Module>,
    /// The guest program's hash, which names its module in a trace and in an error.
    pub hash: u64,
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
    let program = measured::spent(measured::Span::ProgramChecks, || {
        modules.program(bound.address, memory)
    })?;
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
        let checked = || modules.fetch(address, memory);
        fetch = Some(measured::spent(measured::Span::ProgramChecks, checked)?);
    }
    let code = (kind == ShaderStage::Vertex, &program.code);
    let input_enable = registers.get(PIXEL_INPUT_ENABLE);
    let modes = (input_enable, modules.floats());
    // The first pass finds where the program's image descriptors and untyped loads' V#s are;
    // the second is given their words, so each image has the shape its descriptor says and
    // each untyped load the format its V# says.
    let orders = match kind {
        ShaderStage::Pixel => super::color_order::orders(registers),
        _ => [shader::COLOR_IN_ORDER; 8],
    };
    let rates = [
        registers.get(INSTANCE_STEP_RATE_0),
        registers.get(INSTANCE_STEP_RATE_0 + 1),
    ];
    let key = || {
        let key = Key::new(code, modes, &user_data, fetch.as_deref())
            .with_color_orders(orders)
            .with_step_rates(rates);
        match kind {
            ShaderStage::Pixel => key.with_pixel(registers),
            _ => key,
        }
    };
    let first = modules.module(&key(), program.found.hash)?;
    let images = !first.resources.images.is_empty();
    let untyped = !first.resources.untyped.is_empty();
    let pixel = (kind == ShaderStage::Pixel && modules.reads_attachments).then_some(registers);
    let (numbers, fetched) = match images {
        true => second::numbered(&first, &user_data, memory, pixel)?,
        false => Default::default(),
    };
    let mut module = Arc::clone(&first);
    if images || untyped {
        let tables = match images {
            true => image_tables(&first, modules, &user_data, memory)?,
            false => Vec::new(),
        };
        let formats = match untyped {
            true => untyped_formats(&first, modules, &user_data, memory)?,
            false => Vec::new(),
        };
        let wanted = (tables, formats, numbers, fetched);
        // The same words as this module's last second pass: the same key, so its module.
        let held = modules.seconds.get(&(Arc::as_ptr(&first) as usize));
        match held.filter(|(held, words, _)| Arc::ptr_eq(held, &first) && *words == wanted) {
            Some((_, _, second)) => module = Arc::clone(second),
            None => {
                let mut second = key();
                if images {
                    second = second.with_tables(wanted.0.clone());
                }
                if untyped {
                    second = second.with_untyped(wanted.1.clone());
                }
                second = second.with_numbered(wanted.2.clone());
                second = second.with_fetched(wanted.3.clone());
                module = modules.module(&second, program.found.hash)?;
                if modules.seconds.len() >= KEPT_MODULES {
                    modules.seconds.clear();
                }
                let entry = (Arc::clone(&first), wanted, Arc::clone(&module));
                modules.seconds.insert(Arc::as_ptr(&first) as usize, entry);
            }
        }
    }
    Ok(Stage {
        module,
        hash: program.found.hash,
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
    let vertex_words = modules.link(&vertex.module, (0, false), &Some)?;
    let route = pixel_inputs::route(registers, &pixel.module)?;
    let set = (1, pixel_inputs::early_tests(registers));
    let pixel_words = modules.link(&pixel.module, set, &route)?;
    Ok([(vertex, vertex_words), (pixel, pixel_words)])
}

#[cfg(test)]
#[path = "tests/stages.rs"]
mod tests;
