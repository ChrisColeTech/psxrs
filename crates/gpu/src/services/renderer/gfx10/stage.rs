//! A draw's programs, translated, with what they read.
//!
//! **A draw that writes no colour can have a pixel program bound.** With no colour written and
//! none of `PIXEL_RUNS` in `DB_SHADER_CONTROL` (no kill, no depth, stencil or coverage export,
//! no exec-on-noop), the hardware never launches the pixel wave, so the program is left out
//! whatever its code does: what its lanes or stores would do never happens. reference-matched:
//! AnyPS5 `State.cpp:3071-3083` (`PixelProgramSkipped`), rps5e `pipeline/provider.rs:6312`.
//! Any of those bits is refused by name.
//!
//! **A program that discards.** Its discards are the lanes outside EXEC at an export carrying
//! the valid mask: the hardware writes no colour there whatever `DB_SHADER_CONTROL` says, as a
//! device's discard doesn't. `KILL_ENABLE` only tells the DB whether it may test and write
//! depth and stencil before the program runs; without it and with an early `Z_ORDER`, it does,
//! so a discarded pixel's depth and stencil are still written. A device's discard tests after
//! the program, so the two differ only in a draw that writes depth or stencil: that one is
//! refused by name (it would need the module's early tests).

use std::sync::Arc;

use shader::{CompiledShader, ExportTarget, FetchedBuffer, Operation, ShaderBinary};

use super::fetch::{self, Indices};
use super::modules::Modules;
use super::reader::Reader;
use super::resources::Guest;
use super::{programs, refuse, resources};
use crate::constants::gfx10_draw::*;
use crate::formats::{rectangles, spirv};
use crate::model::Error;
use crate::services::gfx10_times::{Part, timed};
use crate::services::renderer::request::StageRequest;

/// Compiles for the device. `preserves` says whether it can keep special floats. If it isn't
/// said, every gfx10 module asks for that, and is invalid on a device that can't.
/// The module is kept with its whole input (`modules`), so it is compiled once for each input.
fn compile(
    binary: &mut ShaderBinary,
    preserves: bool,
    modules: &Modules,
) -> Result<Arc<super::modules::Module>, Error> {
    binary.registers.preserves_special_floats = Some(preserves);
    binary.registers.rounds_each_operation = modules.rounds_each_operation;
    modules.compile(binary)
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

/// The vertex stage, with the module that makes rectangles of its triangles in a rectangle
/// list, and each formatted load with its binding.
pub(super) struct Vertex {
    pub stage: StageRequest,
    pub geometry: Option<Vec<u32>>,
    pub fetched: Vec<(u32, FetchedBuffer)>,
    /// A fast-launch program's mesh shape (`mesh.rs`).
    pub mesh: Option<shader::MeshShape>,
}

/// The vertex stage. `layers` is how many layers the view of the draw's target has.
pub(super) fn vertex(
    reader: Reader<'_>,
    (layers, rectangle_list): (u32, bool),
    indices: &Indices,
    preserves: bool,
    guest: Guest<'_>,
) -> Result<Vertex, Error> {
    let mut binary = timed(Part::VertexProgram, || {
        programs::vertex(reader, layers, guest.memory)
    })?;
    let loads = timed(Part::VertexFetch, || {
        fetch::plan(&mut binary, (guest.memory, guest.modules))
    })?;
    let program = timed(Part::VertexCompile, || {
        compile(&mut binary, preserves, guest.modules)
    })?;
    let geometry = rectangle_list.then(|| {
        timed(Part::VertexGeometry, || {
            rectangles::module(&attributes(&program))
        })
    });
    let sources = guest.with(&binary.registers.user_sgprs);
    super::table_use::binding(programs::VERTEX.named(reader));
    let bound = timed(Part::VertexBound, || {
        resources::bound(&program, sources, Some((&loads, indices)))
    })?;
    let stage = StageRequest {
        bound,
        spirv: timed(Part::VertexRelink, || program.in_set_zero())?,
        trace: None,
    };
    let planned = program.resources.fetched.iter();
    let fetched = planned.filter_map(|planned| {
        let load = loads.get(planned.load as usize)?;
        Some((planned.binding, load.clone()))
    });
    Ok(Vertex {
        stage,
        geometry,
        fetched: fetched.collect(),
        mesh: binary.registers.mesh,
    })
}

/// The pixel stage. It is `None` when the draw writes no colour and nothing in
/// `DB_SHADER_CONTROL` makes the hardware run the program bound. `shape` is the target's layers
/// and whether the draw is a rectangle list; `writes_depth`, whether it writes depth or stencil.
pub(super) fn pixel(
    reader: Reader<'_>,
    (writes_color, writes_depth, shape): (bool, bool, (u32, bool)),
    preserves: bool,
    guest: Guest<'_>,
) -> Result<Option<(StageRequest, Vec<u32>)>, Error> {
    let memory = guest.memory;
    if !writes_color {
        // The hardware launches no pixel wave (the module's notes).
        let what = "a pixel program that runs without colour";
        reader.only(SHADER_CONTROL, !PIXEL_RUNS, what)?;
        return Ok(None);
    }
    let mut binary = programs::pixel(reader, shape, memory)?;
    let program = compile(&mut binary, preserves, guest.modules)?;
    let discards = |operation: &Operation| matches!(operation, Operation::Discard { .. });
    let control = reader.get(SHADER_CONTROL)?;
    let early = control & Z_ORDER_EARLY != 0 && control & KILL_ENABLE == 0;
    if writes_depth && early && program.ir.block.iter().any(discards) {
        // The module's notes: the DB writes a discarded pixel's depth before the program.
        return refuse(format!(
            "a pixel program that discards in a draw that writes depth or stencil, tested \
             before the program (context register {SHADER_CONTROL:#x} is {control:#x})"
        ));
    }
    let route = |input: u32| programs::input_route(reader, &program, input);
    let sources = guest.with(&binary.registers.user_sgprs);
    super::table_use::binding(programs::PIXEL.named(reader));
    // The render targets it exports to (`colors::exported`).
    let mut exports: Vec<u32> = program.ir.block.iter().filter_map(exported).collect();
    exports.sort_unstable();
    exports.dedup();
    let stage = StageRequest {
        spirv: spirv::relink(&program.spirv, 1, &route)?.into(),
        bound: resources::bound(&program, sources, None)?,
        trace: None,
    };
    Ok(Some((stage, exports)))
}

/// The render target an operation exports to, if it is such an export.
fn exported(operation: &Operation) -> Option<u32> {
    match operation {
        Operation::Export {
            target: ExportTarget::RenderTarget(index),
            ..
        } => Some(u32::from(*index)),
        _ => None,
    }
}
