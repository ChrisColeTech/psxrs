//! The program a dispatch runs, from the queue's registers, compiled once per program and
//! state (`compile_dispatch`). There is no shader object: the registers are made into one, so
//! `AgcProgram::binary` checks them as it checks a program read from a file.

use std::collections::HashMap;

use os::GuestAccess;
use shader::gfx10::WaveSize;
use shader::{
    AgcProgram, AgcRegister, AgcShader, AgcSpecials, AgcStage, DispatchModule, TexelNumber,
    compile_dispatch, fetch_plan,
};

use super::super::State;
use super::refusals::not_compiled;
use crate::constants::gfx10_dispatch::*;
use crate::model::Error;
use crate::services::renderer::gfx10::code;
use crate::services::renderer::gfx10::dispatch_images::DispatchTexture;

/// What makes two dispatches run the same module.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) struct Key {
    code: Vec<u8>,
    registers: [u32; 5],
    user_words: usize,
    initiator_bits: u32,
}

/// Compiled modules by program and state. A module that depends on user-data bits (a
/// formatted store's V#, `Program::requires`) is kept beside the others for the same program,
/// and a dispatch takes the one compiled for its bits. A program that doesn't compile isn't
/// kept: it stops the dispatch.
#[derive(Default)]
pub(crate) struct Modules(HashMap<Key, Vec<DispatchModule>>);

fn none() -> AgcRegister {
    AgcRegister { index: 0, value: 0 }
}

/// The program's object, made from the registers.
fn program(state: &State, code: Vec<u8>, initiator: u32) -> AgcProgram {
    let register = |index: usize| AgcRegister {
        index: index as u32,
        value: state.shader(index),
    };
    let indices = [
        GROUP_SIZE,
        GROUP_SIZE + 1,
        GROUP_SIZE + 2,
        RESOURCES,
        RESOURCES_2,
    ];
    let shader = AgcShader {
        stage: AgcStage::Compute,
        // The initiator's CS_W32_EN: the dispatch's waves have 32 lanes.
        wave: match initiator & WAVE32 {
            0 => WaveSize::Wave64,
            _ => WaveSize::Wave32,
        },
        shader_bytes: 0,
        context: Vec::new(),
        shader: indices.into_iter().map(register).collect(),
        specials: AgcSpecials {
            geometry_control: none(),
            stages_enable: none(),
            dispatch_modifier: initiator & USE_THREAD_DIMENSIONS,
            user_data_range: [0, 0],
            draw_modifier: 0,
            output_primitive: none(),
            user_vgprs: none(),
        },
        inputs: Vec::new(),
        outputs: Vec::new(),
    };
    AgcProgram {
        object_offset: 0,
        code_offset: 0,
        shader,
        code,
        hash: state.shader(CHECKSUM),
    }
}

impl Modules {
    /// The module for the bound program and its user data, compiled on first use. A program
    /// that doesn't compile stops the dispatch by name, with the translator's reason. `numbers`
    /// are the integer texels of its stored images (`images::texel_numbers`), by binding.
    pub fn get(
        &mut self,
        state: &State,
        (initiator, numbers): (u32, &[(u32, TexelNumber)]),
        memory: &dyn GuestAccess,
    ) -> Result<(&DispatchModule, Vec<u32>), Error> {
        let low = u64::from(state.shader(PROGRAM_LOW));
        let high = u64::from(state.shader(PROGRAM_HIGH) & PROGRAM_HIGH_MASK);
        let start = (high << u32::BITS | low) << PROGRAM_SHIFT;
        if start == 0 {
            return Err(refused("has no program bound"));
        }
        let code = code::read(start, state.shader(CHECKSUM), memory)?;
        let program = program(state, code, initiator);
        let count = program
            .user_data_count()
            .map_err(|error| refused(&error.to_string()))?;
        let user_data: Vec<u32> = (0..count)
            .map(|index| state.shader(USER_DATA + index))
            .collect();
        let key = Key {
            code: program.code.clone(),
            registers: [
                GROUP_SIZE,
                GROUP_SIZE + 1,
                GROUP_SIZE + 2,
                RESOURCES,
                RESOURCES_2,
            ]
            .map(|index| state.shader(index)),
            user_words: count,
            initiator_bits: initiator & (USE_THREAD_DIMENSIONS | WAVE32),
        };
        let mut read = |address: u64| {
            let mut bytes = [0; 4];
            memory.read(address, &mut bytes).ok()?;
            Some(u32::from_le_bytes(bytes))
        };
        let modules = self.0.entry(key).or_default();
        let mut fits = |module: &DispatchModule| {
            let requires = &module.program().requires;
            let formats = module.store_formats(&user_data, &mut read);
            requires.iter().all(|word| word.holds(&user_data))
                && module.texel_numbers() == numbers
                && formats.is_ok_and(|formats| module.compiled_for(&formats))
                && module.loads_fit(&user_data, &mut read)
        };
        if let Some(index) = modules.iter().position(&mut fits) {
            return Ok((&modules[index], user_data));
        }
        // A formatted store through a V# in a table is compiled for the words the module works out
        // (`DispatchModule::store_formats`): words of 0 first, then the words found.
        let mut formats = Vec::new();
        for _ in 0..FORMAT_ROUNDS {
            let compiled = program.binary(user_data.clone()).and_then(|mut binary| {
                binary.registers.texel_numbers = numbers.to_vec();
                binary.registers.store_formats = formats.clone();
                // Formatted loads: compiled for their V#s' shapes, as a draw's are.
                let loads = fetch_plan(&binary)?.evaluate(&user_data, &mut read)?;
                binary.registers.buffer_shapes = loads.iter().map(|load| load.shape).collect();
                compile_dispatch(&binary)
            });
            let module = compiled.map_err(|reason| {
                let hash = state.shader(CHECKSUM);
                refused(&not_compiled(
                    (start, hash),
                    &user_data,
                    &reason.to_string(),
                ))
            })?;
            let found = module.store_formats(&user_data, &mut read);
            formats = found.map_err(|error| refused(&format!("isn't run: {error}")))?;
            if module.compiled_for(&formats) {
                modules.push(module);
                return Ok((&modules[modules.len() - 1], user_data));
            }
        }
        let text = format!("at {start:#x}: its formatted stores' V#s change with their format");
        Err(refused(&text))
    }
}

/// Compiles of one program for its formatted stores' V#s: the first with words of 0 finds
/// them, the second is compiled for them. A format can't change a V# the dispatch works out
/// before the program runs, so a third is never needed.
const FORMAT_ROUNDS: usize = 2;

/// A refused check, naming what it was given for the shader track: the T#s and user words.
pub(super) fn unchecked(
    error: shader::Error,
    (name, textures, user_data): (&str, &[DispatchTexture], &[u32]),
) -> Error {
    let words: Vec<_> = textures.iter().map(|it| (it.binding, it.words)).collect();
    let given = format!("T#s {words:08x?}, user words {user_data:08x?}");
    refused(&format!("{name} isn't run: {error} ({given})"))
}

pub(super) fn named(state: &State) -> String {
    let low = u64::from(state.shader(PROGRAM_LOW));
    let high = u64::from(state.shader(PROGRAM_HIGH) & PROGRAM_HIGH_MASK);
    let start = (high << u32::BITS | low) << PROGRAM_SHIFT;
    format!("at {start:#x} (hash {:08x})", state.shader(CHECKSUM))
}

pub(super) fn refused(reason: &str) -> Error {
    Error::Unsupported(format!("a gfx10 dispatch's program {reason}"))
}
