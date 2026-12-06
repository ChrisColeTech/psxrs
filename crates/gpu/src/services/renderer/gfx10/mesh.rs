//! Fast-launch draws: `VGT_SHADER_STAGES_EN` (`0x2d5`) with `GS_FAST_LAUNCH` (bits 19-20) 1,
//! as GTA VI's `0x82030` (ES and GS on, `PRIMGEN_EN`). The console starts the NGG program once
//! for each primitive, with one vertex and one primitive a subgroup, so the device draws it as
//! a mesh program of `count` workgroups (`platform/mesh.rs`); the program reads its vertex by
//! itself, so the draw has no vertex streams.
//!
//! reference-matched: AnyPS5 `Graphics/src/State.cpp:1485-1487` (fast launch is the mode 1)
//! and `Draw.cpp:1889-1910` (indexed fast-launch draws are refused; a draw of fewer indices
//! than one primitive's draws nothing; one workgroup a primitive).

use shader::MeshShape;

use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::{MESH_OUTPUTS, POSITION_CONTROL, STAGES};
use crate::model::Error;
use crate::model::gfx10::DrawSource;

const FAST_LAUNCH_SHIFT: u32 = 19;
const FAST_LAUNCH_BITS: u32 = 3;
const FAST_LAUNCH: u32 = 1;

/// Whether the draw is a fast-launch (mesh) draw. An indexed one, and another launch mode, are
/// refused by name.
pub(super) fn fast_launch(reader: Reader<'_>, source: DrawSource) -> Result<bool, Error> {
    let stages = reader.get(STAGES)?;
    match stages >> FAST_LAUNCH_SHIFT & FAST_LAUNCH_BITS {
        0 => Ok(false),
        FAST_LAUNCH if matches!(source, DrawSource::Indexed { .. }) => refuse(format!(
            "an indexed fast-launch (mesh) draw: context register {STAGES:#x} is {stages:#x}"
        )),
        FAST_LAUNCH => Ok(true),
        mode => refuse(format!(
            "fast launch mode {mode}: context register {STAGES:#x} is {stages:#x}"
        )),
    }
}

/// The context registers the vertex program is given: its position control, and a fast-launch
/// program's output limits (`MESH_OUTPUTS`), which make its mesh shape.
pub(super) fn vertex_context(reader: Reader<'_>) -> Result<&'static [usize], Error> {
    const VERTEX: [usize; 1] = [POSITION_CONTROL];
    const MESH: [usize; 3] = [POSITION_CONTROL, MESH_OUTPUTS[0], MESH_OUTPUTS[1]];
    let stages = reader.get(STAGES)?;
    Ok(match stages >> FAST_LAUNCH_SHIFT & FAST_LAUNCH_BITS {
        FAST_LAUNCH => &MESH,
        _ => &VERTEX,
    })
}

/// The mesh shape of a draw that `fast_launch` says is one, which its program must have; a
/// program with one in a draw that isn't, and the other way round, are refused.
pub(super) fn shape(fast: bool, program: Option<MeshShape>) -> Result<Option<MeshShape>, Error> {
    match (fast, program) {
        (true, None) => refuse("a fast-launch draw whose program isn't a mesh program"),
        (false, Some(_)) => refuse("a mesh program in a draw without fast launch"),
        (_, program) => Ok(program),
    }
}

#[cfg(test)]
#[path = "tests/mesh.rs"]
mod tests;
