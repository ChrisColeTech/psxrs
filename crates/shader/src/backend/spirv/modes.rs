use rspirv::spirv::{Capability, ExecutionMode, ExecutionModel, Word};

use super::Emitter;
use crate::model::{ExportTarget, Generation, ShaderStage};

use super::mesh::MESH_SPIRV_MINOR;

const FLOAT_CONTROLS: &str = "SPV_KHR_float_controls";
const MESH_EXTENSION: &str = "SPV_EXT_mesh_shader";
const FLOAT_BITS: u32 = 32;

pub(super) fn execution_model(stage: ShaderStage) -> ExecutionModel {
    match stage {
        ShaderStage::Vertex => ExecutionModel::Vertex,
        ShaderStage::Pixel => ExecutionModel::Fragment,
        ShaderStage::Compute => ExecutionModel::GLCompute,
        ShaderStage::Mesh => ExecutionModel::MeshEXT,
    }
}

/// The module's SPIR-V minor version: 1.4 for a mesh program (SPV_EXT_mesh_shader).
pub(super) fn minor_version(stage: ShaderStage, minor: u8) -> u8 {
    match stage {
        ShaderStage::Mesh => MESH_SPIRV_MINOR,
        _ => minor,
    }
}

impl Emitter<'_> {
    /// A mesh program's workgroup and output limits, triangles out.
    fn mesh_modes(&mut self, function: Word) {
        let Some(shape) = self.binary.registers.mesh else {
            return;
        };
        self.builder.extension(MESH_EXTENSION);
        self.builder.capability(Capability::MeshShadingEXT);
        let size = self.binary.registers.workgroup_size;
        self.builder
            .execution_mode(function, ExecutionMode::LocalSize, size);
        let vertices = [shape.max_vertices];
        self.builder
            .execution_mode(function, ExecutionMode::OutputVertices, vertices);
        let primitives = [shape.max_primitives];
        self.builder
            .execution_mode(function, ExecutionMode::OutputPrimitivesEXT, primitives);
        self.builder
            .execution_mode(function, ExecutionMode::OutputTrianglesEXT, []);
    }

    /// The entry point's execution modes.
    pub(super) fn execution_modes(&mut self, function: Word) {
        match self.binary.stage {
            ShaderStage::Compute => self.builder.execution_mode(
                function,
                ExecutionMode::LocalSize,
                self.binary.registers.workgroup_size,
            ),
            ShaderStage::Pixel => {
                self.builder
                    .execution_mode(function, ExecutionMode::OriginUpperLeft, []);
                if self.outputs.contains_key(&ExportTarget::Depth) {
                    self.builder
                        .execution_mode(function, ExecutionMode::DepthReplacing, []);
                }
            }
            ShaderStage::Mesh => self.mesh_modes(function),
            ShaderStage::Vertex => {}
        }
        self.reconverge(function);
        let (binary, earlier) = (self.binary, self.binary.generation == Generation::Gfx10);
        let preserves = binary.registers.preserves_special_floats;
        if binary.stage != ShaderStage::Compute && preserves.unwrap_or(earlier) {
            self.keep_special_floats(function);
        }
    }

    /// Without this a driver may compile as if no float were NaN, an infinity or -0.0, and
    /// one did, for gfx7 and gfx10 modules (docs/waves/RDNA.md, "What the GPU showed" and
    /// "The gfx7 check"). It needs the Vulkan 1.2 property
    /// `shaderSignedZeroInfNanPreserveFloat32`. Compute modules do not declare it.
    fn keep_special_floats(&mut self, function: Word) {
        let mode = ExecutionMode::SignedZeroInfNanPreserve;
        self.builder.extension(FLOAT_CONTROLS);
        self.builder
            .capability(Capability::SignedZeroInfNanPreserve);
        self.builder.execution_mode(function, mode, [FLOAT_BITS]);
    }
}
