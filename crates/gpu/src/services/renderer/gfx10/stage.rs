//! A draw's programs, translated, with what they read.
//!
//! **A draw that writes no colour can have a pixel program bound.** rps5e
//! (`pipeline/provider.rs:6312`) and AnyPS5 (`State.cpp:3071-3083`) don't run it when
//! `DB_SHADER_CONTROL` asks for nothing more. Whether the hardware does isn't known. The
//! program is left out only if its instructions also show that running it would change nothing,
//! or, when they can't, its translation does.

use std::sync::Arc;

use shader::{CompiledShader, ExportTarget, FetchedBuffer, Operation, ShaderBinary};

use super::fetch::{self, Indices};
use super::modules::Modules;
use super::reader::Reader;
use super::resources::Guest;
use super::{code, programs, refuse, resources};
use crate::constants::gfx10_draw::*;
use crate::formats::{rectangles, spirv};
use crate::model::Error;
use crate::services::gfx10_times::{Part, timed};
use crate::services::renderer::request::StageRequest;

/// `DB_SHADER_CONTROL` in the title's draw without colour whose program needs its translation
/// to be asked: only the order of the depth test, early and then late (bits 4 and 5).
const TITLE_CONTROL: u32 = 0x10;

/// Compiles for the device. `preserves` says whether it can keep special floats. If it isn't
/// said, every gfx10 module asks for that, and is invalid on a device that can't.
/// The module is kept with its whole input (`modules`), so it is compiled once for each input.
fn compile(
    binary: &mut ShaderBinary,
    preserves: bool,
    modules: &Modules,
) -> Result<Arc<super::modules::Module>, Error> {
    binary.registers.preserves_special_floats = Some(preserves);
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
    let loads = timed(Part::VertexFetch, || fetch::plan(&mut binary, guest.memory))?;
    let program = timed(Part::VertexCompile, || {
        compile(&mut binary, preserves, guest.modules)
    })?;
    let geometry = rectangle_list.then(|| {
        timed(Part::VertexGeometry, || {
            rectangles::module(&attributes(&program))
        })
    });
    let sources = guest.with(&binary.registers.user_sgprs);
    let bound = timed(Part::VertexBound, || {
        resources::bound(&program, sources, Some((&loads, indices)))
    })?;
    let stage = StageRequest {
        bound,
        spirv: timed(Part::VertexRelink, || program.in_set_zero())?,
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

/// Whether the translated pixel program exports colour and has no other effect. The
/// translation follows which lanes are on. A program that turns on helper lanes (`s_wqm`) and
/// then puts back the lanes it saved has no discard, and one that loses a lane has one. A
/// discard that may or may not happen is one, so a lane that depends on data is never kept.
///
/// **This also needs:**
/// - the title's own `DB_SHADER_CONTROL`. So nothing in it asks for a kill, a coverage mask, a
///   depth or stencil export or ordered access, and the order of the depth test is the only one
///   that a title was seen to use. `programs::pixel` needs no depth export format either;
/// - code whose lanes the translation may be asked about (`code::unfollowed`).
///
/// The rest is refused before any draw is made: alpha to coverage (`0x2dc`) and the sample
/// counter's control (`0x001`), which aren't among the known registers, and the events that
/// start or write a count, which the decoder doesn't have. The samples a draw passes don't
/// depend on a program that does none of this, so leaving it out can't change a count.
/// Helper lanes are never pixels that are drawn, and without the program there are none.
fn only_exports_colour(
    reader: Reader<'_>,
    (shape, preserves): ((u32, bool), bool),
    guest: Guest<'_>,
    code: &[u8],
) -> Result<bool, Error> {
    reader.equals(SHADER_CONTROL, TITLE_CONTROL, "what the pixel program does")?;
    if let Some(what) = code::unfollowed(code)? {
        return refuse(what);
    }
    let mut binary = programs::pixel(reader, shape, guest.memory)?;
    let program = compile(&mut binary, preserves, guest.modules)?;
    Ok(program.ir.block.iter().all(|operation| match operation {
        Operation::Export { target, .. } => matches!(target, ExportTarget::RenderTarget(_)),
        Operation::End => true,
        Operation::StoreDword { .. }
        | Operation::StoreTexel { .. }
        | Operation::AtomicTexel { .. }
        | Operation::Discard { .. }
        | Operation::Shared { .. }
        | Operation::Barrier { .. } => false,
    }))
}

/// The pixel stage. It is `None` when the draw writes no colour and the program bound, if
/// there is one, could change nothing. `shape` is the target's layers and whether the draw is
/// a rectangle list.
pub(super) fn pixel(
    reader: Reader<'_>,
    (writes_color, shape): (bool, (u32, bool)),
    preserves: bool,
    guest: Guest<'_>,
) -> Result<Option<StageRequest>, Error> {
    let memory = guest.memory;
    if !writes_color {
        let what = "a pixel program that runs without colour";
        reader.only(SHADER_CONTROL, !PIXEL_RUNS, what)?;
        if programs::PIXEL.start(reader) == 0 {
            return Ok(None);
        }
        let bytes = programs::PIXEL.read(reader, memory)?;
        let Some(what) = code::effect(&bytes)? else {
            return Ok(None);
        };
        let what =
            format!("a draw with no colour output whose pixel program could do something: {what}");
        // Only a clear answer counts. Without a reason, it has another effect.
        let why = match only_exports_colour(reader, (shape, preserves), guest, &bytes) {
            Ok(true) => return Ok(None),
            Ok(false) => String::new(),
            Err(error) => format!(": {error}"),
        };
        return refuse(format!(
            "{what}, and its translation can't rule that out{why}"
        ));
    }
    let mut binary = programs::pixel(reader, shape, memory)?;
    let program = compile(&mut binary, preserves, guest.modules)?;
    let discards = |operation: &Operation| matches!(operation, Operation::Discard { .. });
    if program.ir.block.iter().any(discards) {
        // The register's bit for this is off, or `programs::pixel` would have refused it.
        return refuse(format!(
            "a pixel program that discards, while context register {SHADER_CONTROL:#x} is {:#x}",
            reader.get(SHADER_CONTROL)?
        ));
    }
    let route = |input: u32| programs::input_route(reader, &program, input);
    let sources = guest.with(&binary.registers.user_sgprs);
    Ok(Some(StageRequest {
        spirv: spirv::relink(&program.spirv, 1, &route)?.into(),
        bound: resources::bound(&program, sources, None)?,
    }))
}
