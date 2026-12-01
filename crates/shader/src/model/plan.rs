use super::{Program, ValueId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BufferResource {
    pub value: ValueId,
    pub user_sgpr_base: u8,
    pub descriptor: [u32; 4],
    pub descriptor_set: u32,
    pub binding: u32,
}

/// A T# found in user data. A short (128-bit) descriptor leaves the upper four words zero.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImageResource {
    pub value: ValueId,
    pub user_sgpr_base: u8,
    pub descriptor: [u32; 8],
    pub descriptor_set: u32,
    pub binding: u32,
}

/// An S# found in user data.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SamplerResource {
    pub value: ValueId,
    pub user_sgpr_base: u8,
    pub descriptor: [u32; 4],
    pub descriptor_set: u32,
    pub binding: u32,
}

/// Bindings are assigned in one descriptor set: buffers, then images, then samplers, each group
/// ordered by its user-data position.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ResourcePlan {
    pub buffers: Vec<BufferResource>,
    pub images: Vec<ImageResource>,
    pub samplers: Vec<SamplerResource>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompiledShader {
    pub ir: Program,
    pub constants: Vec<(ValueId, u32)>,
    pub resources: ResourcePlan,
    pub spirv: Vec<u32>,
}
