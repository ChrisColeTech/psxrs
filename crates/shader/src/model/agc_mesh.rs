//! A fast-launch primitive program's registers (`MeshShape`): what AnyPS5 checks and computes
//! for one (`Graphics/src/State.cpp:1428-1487`, reference-matched), restricted to the shape
//! GTA VI's programs have: one point in a subgroup, triangles out.

use super::{AgcRegister, AgcShader, DispatchEntry, Error, Generation, MeshShape};
use crate::constants::agc::*;

fn refuse(field: &'static str, reason: impl Into<String>) -> Error {
    Error::decode(Generation::Gfx10, 0, field, reason)
}

fn value(table: &[AgcRegister], index: u32, field: &'static str) -> Result<u32, Error> {
    let found = table.iter().find(|register| register.index == index);
    found
        .map(|register| register.value)
        .ok_or_else(|| refuse(field, format!("no register 0x{index:x}")))
}

/// The workgroup and outputs of a fast-launch program, and the shared memory its RSRC2 gives
/// (`resources`), as a dispatch entry with no thread or group numbers in registers.
pub(super) fn shape(
    shader: &AgcShader,
    resources: u32,
    wave: u32,
) -> Result<(MeshShape, DispatchEntry), Error> {
    let group = shader.specials.geometry_control.value;
    let (primitives, vertices) = (
        group & MESH_GROUP_FIELD,
        group >> MESH_GROUP_VERTICES_SHIFT & MESH_GROUP_FIELD,
    );
    if (vertices, primitives) != (1, 1) {
        let text = format!("0x{group:x}: a fast launch of other than one vertex and primitive");
        return Err(refuse("GE_CNTL", text));
    }
    let output = shader.specials.output_primitive.value;
    if output != MESH_TRIANGLES {
        let text = format!("{output}: only triangles are output");
        return Err(refuse("VGT_GS_OUT_PRIM_TYPE", text));
    }
    let max_vertices = value(
        &shader.context,
        MESH_MAX_VERTICES,
        "GE_MAX_OUTPUT_PER_SUBGROUP",
    )?;
    let amplification = value(&shader.context, MESH_AMPLIFICATION, "GE_NGG_SUBGRP_CNTL")?;
    let max_primitives = amplification & MESH_GROUP_FIELD;
    let limits = 1..=u32::from(u8::MAX) + 1;
    if !limits.contains(&max_vertices) || !limits.contains(&max_primitives) {
        let text = format!("{max_vertices} vertices and {max_primitives} primitives at most");
        return Err(refuse("GE_MAX_OUTPUT_PER_SUBGROUP", text));
    }
    let threads = max_vertices.max(max_primitives).div_ceil(wave) * wave;
    let entry = DispatchEntry {
        group_ids: [false; 3],
        thread_ids: 0,
        ends_inside_group: false,
        shared_dwords: (resources >> GEOMETRY_SHARED_SHIFT & GEOMETRY_SHARED_MASK)
            * GEOMETRY_SHARED_BLOCK_DWORDS,
    };
    let shape = MeshShape {
        threads,
        max_vertices,
        max_primitives,
    };
    Ok((shape, entry))
}
