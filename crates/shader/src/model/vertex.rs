//! Vertex input: what the fetch shader a vertex program calls leaves in registers. The draw
//! supplies that data through vertex input state.

/// One attribute a fetch shader loads: `components` consecutive VGPRs from `register`, read
/// from the V# at dword `table_dword` behind the pointer in SGPR pair `table_register`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FetchAttribute {
    pub register: u8,
    pub components: u8,
    pub table_register: u8,
    pub table_dword: u32,
    /// The VGPR the load is indexed by: 0 is the vertex index, another one an instance index.
    pub index_register: u8,
    /// The immediate byte offset of the load.
    pub offset: u16,
}

/// What a fetch shader's code says it does.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FetchShader {
    pub attributes: Vec<FetchAttribute>,
    /// The user-data SGPR added to the vertex index, when the shader adds one.
    pub vertex_offset_register: Option<u8>,
    /// The user-data SGPR added to an instance index.
    pub instance_offset_register: Option<u8>,
    /// The length of the code up to and including its return.
    pub code_bytes: usize,
}

/// A vertex input location the compiled module reads: entry `fetch_index` of the fetch
/// shader's table (`ShaderRegisters::fetch`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VertexInput {
    pub location: u8,
    pub fetch_index: u8,
}
