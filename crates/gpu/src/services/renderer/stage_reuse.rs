//! A draw's two stages, each reused when its inputs are the last draw's (docs/waves/
//! FLWIN-DRAW.md D3). A stage's load (`stages::stage`, then its link) depends on its program,
//! its fetch shader, the registers it reads, its user data, and the guest memory its second
//! pass reads through the user data (descriptors behind pointers). Each stage keeps the last
//! load's inputs and result. A draw whose registers are equal word for word, whose user data
//! is equal in every word the load read (each word's shape bits, which the module key keeps,
//! and the words its second pass and fetch-shader call read whole: `Used`), whose program and
//! fetch shader are the same kept ones (`sources.rs` checks their bytes), and whose memory reads
//! are unchanged (the write watch since the stamp kept for each, or a read that compares every
//! byte) takes the kept module and linked words, with its own user data. **Anything else loads
//! as before**, and keeps the new result. Equality is never taken from a hash.

use std::sync::{Arc, Mutex, PoisonError};

use os::GuestAccess;
use os::watch::Stamp;
use shader::{FetchShader, ShaderStage, WordPath};

use super::super::modules::{Modules, Program};
use super::{Stage, pixel_inputs, pointer, stage, words_at};
use crate::constants::registers::*;
use crate::model::draw_state::stage_program;
use crate::model::{Error, Registers};
use crate::services::kept::{KeyMap, Shared};
use crate::services::measured;

/// Everything a stage's load reads from the registers: the program's address and user data,
/// and the other registers' words (`words`), in an order fixed by the stage's kind.
#[derive(Debug, PartialEq)]
pub(super) struct Inputs {
    address: u64,
    user_data: Vec<u32>,
    words: Vec<u32>,
    orders: [[u8; 4]; COLOR_TARGETS as usize],
}

impl Inputs {
    /// What `stages::stage` and the link read for the stage at `base`: both kinds' input
    /// enable and step rates; a pixel stage's targets' orders, primitive type, target 0's blend,
    /// export formats, input controls and depth control.
    pub fn of(registers: &Registers, (base, kind): (u32, ShaderStage)) -> Self {
        let bound = stage_program(registers, base);
        let mut words = vec![registers.get(PIXEL_INPUT_ENABLE)];
        words.extend(registers.run(INSTANCE_STEP_RATE_0, 2));
        let mut orders = [shader::COLOR_IN_ORDER; COLOR_TARGETS as usize];
        if kind == ShaderStage::Pixel {
            orders = super::super::color_order::orders(registers);
            let one = [
                PRIMITIVE_TYPE,
                COLOR_TARGET_MASK,
                BLEND_CONTROL_0,
                COLOR_EXPORT_FORMAT,
                DEPTH_SHADER_CONTROL,
            ];
            words.extend(one.map(|register| registers.get(register)));
            words.extend(registers.run(PIXEL_INPUT_CONTROL_0, PIXEL_INPUT_CONTROLS));
        }
        Self {
            address: bound.address,
            user_data: bound.user_data,
            words,
            orders,
        }
    }
}

/// The input controls a pixel program's inputs can name (`SPI_PS_INPUT_CNTL_0` to `_31`).
const PIXEL_INPUT_CONTROLS: usize = 32;

/// A guest range a load read, the bytes it held, and the look made since they were last
/// found equal (none until then).
type Read = (u64, Vec<u8>, Option<Stamp>);

/// One stage's last load.
pub(in crate::services::renderer) struct Held {
    inputs: Inputs,
    /// The user data the load depended on (`Used`): only that is compared.
    used: Used,
    program: Arc<Program>,
    fetch: Option<(u64, Arc<FetchShader>)>,
    stage: (Arc<super::super::modules::Module>, u64),
    words: Shared<u32>,
    reads: Vec<Read>,
}

/// The vertex and pixel stages' last loads, each by its program's address: draws that take
/// turns between programs each find their own.
pub(in crate::services::renderer) type LastStages = [KeyMap<u64, Held>; 2];

/// The most programs of one kind whose last load is kept; past it, all are let go.
const KEPT_LAST_LOADS: usize = 512;

/// The vertex and pixel stages, each reused or loaded, their modules fitted to one pipeline:
/// the vertex stage's resources in set 0, the pixel stage's in set 1, and each pixel input at
/// the vertex output the input-control registers route to it.
pub(in crate::services::renderer) fn load(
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
    let vertex = (VERTEX_PROGRAM, ShaderStage::Vertex);
    let vertex = kept_or_loaded(registers, vertex, modules, memory, &|_, _| Ok((0, false)))?;
    let set = |registers: &Registers, _: &_| Ok((1, pixel_inputs::early_tests(registers)));
    let pixel = (PIXEL_PROGRAM, ShaderStage::Pixel);
    let pixel = kept_or_loaded(registers, pixel, modules, memory, &set)?;
    Ok([vertex, pixel])
}

/// The set and early tests a stage is linked for.
type Set<'a> = &'a dyn Fn(&Registers, &Stage) -> Result<(u32, bool), Error>;

fn kept_or_loaded(
    registers: &Registers,
    (base, kind): (u32, ShaderStage),
    modules: &mut Modules,
    memory: &dyn GuestAccess,
    set: Set<'_>,
) -> Result<(Stage, Shared<u32>), Error> {
    let inputs = Inputs::of(registers, (base, kind));
    let slot = usize::from(kind == ShaderStage::Pixel);
    if let Some(mut held) = modules.last_stages[slot].remove(&inputs.address)
        && kept(&mut held, &inputs, modules, memory)?
    {
        measured::reuse::stage(true);
        if kind == ShaderStage::Pixel {
            measured::pixel_program(held.stage.1);
        }
        let stage = Stage {
            module: Arc::clone(&held.stage.0),
            hash: held.stage.1,
            user_data: inputs.user_data,
            fetch: held.fetch.as_ref().map(|(_, fetch)| Arc::clone(fetch)),
        };
        let words = held.words.clone();
        modules.last_stages[slot].insert(held.inputs.address, held);
        return Ok((stage, words));
    }
    measured::reuse::stage(false);
    let noting = Noting {
        memory,
        reads: Mutex::default(),
    };
    let (loaded, first) = stage(registers, (base, kind), modules, &noting)?;
    let words = match kind {
        ShaderStage::Pixel => {
            let route = pixel_inputs::route(registers, &loaded.module)?;
            modules.link(&loaded.module, set(registers, &loaded)?, &route)?
        }
        _ => modules.link(&loaded.module, set(registers, &loaded)?, &Some)?,
    };
    let program = modules.program(inputs.address, memory)?;
    // The user-data pair the vertex program calls its fetch shader through.
    let pair = match loaded.fetch {
        Some(_) => modules.fetch_pair(&program)?,
        None => None,
    };
    let fetch = match (&loaded.fetch, pair) {
        (Some(fetch), Some(pair)) => {
            let words = words_at(&WordPath::user_data(pair), &inputs.user_data, memory, 2)?;
            Some((pointer(&words), fetch.clone()))
        }
        _ => None,
    };
    let reads = noting.reads.into_inner();
    let last = &mut modules.last_stages[slot];
    if last.len() >= KEPT_LAST_LOADS {
        last.clear();
    }
    let held = Held {
        used: Used::of(&first, pair, &inputs.user_data),
        inputs,
        program,
        fetch,
        stage: (Arc::clone(&loaded.module), loaded.hash),
        words: words.clone(),
        reads: reads.unwrap_or_else(PoisonError::into_inner),
    };
    last.insert(held.inputs.address, held);
    Ok((loaded, words))
}

#[path = "stage_reuse_kept.rs"]
mod check;
use check::{Noting, Used, kept};

#[cfg(test)]
#[path = "tests/stage_reuse.rs"]
mod tests;
