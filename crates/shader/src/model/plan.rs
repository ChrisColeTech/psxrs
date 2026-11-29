use super::{Program, ValueId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BufferResource {
    pub value: ValueId,
    pub user_sgpr_base: u8,
    pub descriptor: [u32; 4],
    pub descriptor_set: u32,
    pub binding: u32,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ResourcePlan {
    pub buffers: Vec<BufferResource>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompiledShader {
    pub ir: Program,
    pub constants: Vec<(ValueId, u32)>,
    pub resources: ResourcePlan,
    pub spirv: Vec<u32>,
}
