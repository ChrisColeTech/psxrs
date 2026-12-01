//! A draw's programs, translated, with what they read.
//!
//! **A draw that writes no colour can have a pixel program bound.** rps5e
//! (`pipeline/provider.rs:6312`) and AnyPS5 (`State.cpp:3071-3083`) don't run it when
//! `DB_SHADER_CONTROL` asks for nothing more. Whether the hardware does isn't known. The
//! program is left out only if its instructions also show that running it would change nothing.

use os::GuestAccess;
use shader::{CompiledShader, ExportTarget, Operation, ShaderBinary};

use super::reader::Reader;
use super::{code, programs, refuse, resources};
use crate::constants::gfx10_draw::*;
use crate::formats::{rectangles, spirv};
use crate::model::Error;
use crate::services::renderer::request::StageRequest;

fn compile(binary: &ShaderBinary) -> Result<CompiledShader, Error> {
    shader::compile(binary)
        .map_err(|error| Error::Shader(format!("a {:?} program: {error}", binary.stage)))
}

/// The locations of the attributes a vertex program exports, in order.
fn attributes(program: &CompiledShader) -> Vec<u32> {
    let exported = |operation: &Operation| match operation {
        Operation::Export {
            target: ExportTarget::Parameter(index),
            ..
        } => Some(u32::from(*index)),
        _ => None,
    };
    let mut locations: Vec<u32> = program.ir.block.iter().filter_map(exported).collect();
    locations.sort_unstable();
    locations.dedup();
    locations
}

/// The vertex stage, and the module that makes rectangles of its triangles in a rectangle
/// list. `layers` is how many layers the view of the draw's target has.
pub(super) fn vertex(
    reader: Reader<'_>,
    layers: u32,
    rectangle_list: bool,
    memory: &dyn GuestAccess,
) -> Result<(StageRequest, Option<Vec<u32>>), Error> {
    let binary = programs::vertex(reader, layers, memory)?;
    let program = compile(&binary)?;
    let geometry = rectangle_list.then(|| rectangles::module(&attributes(&program)));
    let stage = StageRequest {
        bound: resources::bound(&program, &binary.registers.user_sgprs, memory)?,
        spirv: spirv::relink(&program.spirv, 0, &Some)?,
    };
    Ok((stage, geometry))
}

/// The pixel stage. It is `None` when the draw writes no colour and the program bound, if
/// there is one, could change nothing.
pub(super) fn pixel(
    reader: Reader<'_>,
    writes_color: bool,
    memory: &dyn GuestAccess,
) -> Result<Option<StageRequest>, Error> {
    if !writes_color {
        let what = "a pixel program that runs without colour";
        reader.only(SHADER_CONTROL, !PIXEL_RUNS, what)?;
        if programs::PIXEL.start(reader) == 0 {
            return Ok(None);
        }
        let bytes = programs::PIXEL.read(reader, memory)?;
        return match code::effect(&bytes)? {
            None => Ok(None),
            Some(what) => refuse(format!(
                "a draw with no colour output whose pixel program could do something: {what}"
            )),
        };
    }
    let binary = programs::pixel(reader, memory)?;
    let program = compile(&binary)?;
    let discards = |operation: &Operation| matches!(operation, Operation::Discard { .. });
    if program.ir.block.iter().any(discards) {
        // The register's bit for this is off, or `programs::pixel` would have refused it.
        return refuse(format!(
            "a pixel program that discards, while context register {SHADER_CONTROL:#x} is {:#x}",
            reader.get(SHADER_CONTROL)?
        ));
    }
    // Anything past the low five bits asks for something that isn't built.
    let route = |input: u32| {
        let control = reader.get(PIXEL_INPUTS + input as usize).ok()?;
        (control & !0x1f == 0).then_some(control)
    };
    Ok(Some(StageRequest {
        spirv: spirv::relink(&program.spirv, 1, &route)?,
        bound: resources::bound(&program, &binary.registers.user_sgprs, memory)?,
    }))
}
