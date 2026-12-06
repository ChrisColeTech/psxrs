//! A fast-launch mesh program's entry state (`ShaderStage::Mesh`). The hardware loads the
//! merged wave information into s3, whose bits 24-27 number the wave in its subgroup, and
//! the input point's index into v5, as the first vertex input of an NGG program (AnyPS5
//! builds one workgroup per point: `Graphics/src/Draw.cpp:1889-1910`). Here a subgroup is a
//! workgroup, so the point is the workgroup's number and the wave is the invocation's index
//! over the wave size.

use super::registers::{Registers, Slot};
use crate::constants::gfx10::GEOMETRY_VERTEX_REGISTER;
use crate::model::{Input, ValueKind};

/// The SGPR that holds the merged wave information.
const WAVE_INFO_SGPR: usize = 3;

impl Registers {
    pub(super) fn mesh_inputs(sgpr: &mut [Slot], vgpr: &mut [Slot]) {
        sgpr[WAVE_INFO_SGPR] = Slot::Entry(ValueKind::Input(Input::MeshWaveInfo));
        vgpr[GEOMETRY_VERTEX_REGISTER] = Slot::Entry(ValueKind::Input(Input::GroupId(0)));
    }
}
