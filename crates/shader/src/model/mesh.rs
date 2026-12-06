//! A PS5 primitive-shader program launched without vertices (NGG fast launch,
//! `VGT_SHADER_STAGES_EN` 0x82030): it fetches its own vertices and primitives, sizes its
//! output with `s_sendmsg GS_ALLOC_REQ` and exports one primitive and one vertex per lane. It
//! compiles to a Vulkan mesh shader (`ShaderStage::Mesh`, VK_EXT_mesh_shader): one workgroup
//! per input point of the draw. The registers that size it are AnyPS5's
//! (`Graphics/src/State.cpp:1428-1487`, reference-matched): one vertex and one primitive in,
//! `GE_MAX_OUTPUT_PER_SUBGROUP` (0x1ff) vertices and `GE_NGG_SUBGRP_CNTL` (0x2d3) primitives
//! out, triangles.

/// What a mesh module's workgroup is and the most it can output. The renderer declares the
/// same limits and draws `vkCmdDrawMeshTasksEXT(points, instances, 1)`: one workgroup per
/// point (vertex) of a non-indexed draw. Every invocation writes at most one vertex and one
/// primitive, its own index; the program's `GS_ALLOC_REQ` says how many there are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MeshShape {
    /// Invocations in a workgroup (`LocalSize` x; y and z are 1): the outputs' maximum,
    /// rounded up to whole waves.
    pub threads: u32,
    /// `OutputVertices`.
    pub max_vertices: u32,
    /// `OutputPrimitivesEXT`; the primitives are triangles (`OutputTrianglesEXT`).
    pub max_primitives: u32,
}
