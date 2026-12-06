//! A fast-launch mesh program's entry state (`ShaderStage::Mesh`), as AnyPS5 builds it for a
//! mesh workgroup (`Translation/src/InstructionTranslator.cpp:357-374`, reference-matched):
//! one input point per workgroup, so the subgroup has one vertex and one primitive.
//! - s2: the subgroup's vertices at bit 12 and primitives at bit 22 (1 and 1).
//! - s3, the merged wave information: the wave's vertices (bits 0-7) and primitives (8-15),
//!   1 each in the first wave and 0 in the others; the wave's number in the subgroup (24-27);
//!   the subgroup's waves (28-31) (`Input::MeshWaveInfo`, `backend/spirv/mesh_tail.rs`).
//! - v5: the input point's index, the workgroup's number (AnyPS5 `Graphics/src/Draw.cpp:
//!   1889-1910` launches one workgroup per point).

use super::registers::{Registers, Slot};
use crate::constants::agc::MESH_SUBGROUP_COUNTS;
use crate::constants::gfx10::GEOMETRY_VERTEX_REGISTER;
use crate::model::{Input, ValueKind};

/// The SGPRs that hold the subgroup's counts and the merged wave information.
const SUBGROUP_SGPR: usize = 2;
const WAVE_INFO_SGPR: usize = 3;

impl Registers {
    pub(super) fn mesh_inputs(sgpr: &mut [Slot], vgpr: &mut [Slot]) {
        sgpr[SUBGROUP_SGPR] = Slot::Entry(ValueKind::Constant(MESH_SUBGROUP_COUNTS));
        sgpr[WAVE_INFO_SGPR] = Slot::Entry(ValueKind::Input(Input::MeshWaveInfo));
        vgpr[GEOMETRY_VERTEX_REGISTER] = Slot::Entry(ValueKind::Input(Input::GroupId(0)));
    }
}
