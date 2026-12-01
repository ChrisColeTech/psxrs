//! One draw as the device executes it: everything read out of the registers and guest memory,
//! in the device's own terms.

use ash::vk;

use crate::model::descriptors::Texture;
use crate::model::pipeline_state::{Blend, DepthTest, Raster, Scissor, Viewport};

/// A render target: a host image keyed by the guest address the registers give it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TargetSpec {
    pub address: u64,
    pub width: u32,
    pub height: u32,
    pub format: vk::Format,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DepthSpec {
    pub target: TargetSpec,
    /// The depth the target is cleared to before the draw.
    pub clear: Option<f32>,
    /// The value its stencil plane is cleared to before the draw.
    pub stencil_clear: Option<u32>,
}

impl TargetSpec {
    /// Whether the format has a stencil plane.
    pub fn has_stencil(&self) -> bool {
        self.format == vk::Format::D32_SFLOAT_S8_UINT
    }
}

/// One vertex attribute with the bytes of the buffer it is read from.
pub(crate) struct VertexStream {
    pub location: u32,
    pub format: vk::Format,
    pub stride: u32,
    pub offset: u32,
    pub per_instance: bool,
    pub bytes: Vec<u8>,
}

/// A texture's level 0 as rows of `pitch` texels.
pub(crate) struct TextureSpec {
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub format: vk::Format,
    pub channels: vk::ComponentMapping,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Copy)]
pub(crate) struct SamplerSpec {
    pub magnify: vk::Filter,
    pub minify: vk::Filter,
    pub mip: vk::SamplerMipmapMode,
    pub address: [vk::SamplerAddressMode; 3],
}

/// What a binding of a stage's descriptor set holds.
pub(crate) enum Bound {
    /// A buffer the program reads dwords from.
    Storage(Vec<u8>),
    /// The block of draw words.
    Words(Vec<u8>),
    Texture(TextureSpec),
    /// A texture that is a render target drawn earlier, by its guest address, as the
    /// descriptor that shows it.
    Target(u64, Texture),
    Sampler(SamplerSpec),
}

/// A stage's module and its descriptor set, by binding number.
pub(crate) struct StageRequest {
    pub spirv: Vec<u32>,
    pub bound: Vec<(u32, Bound)>,
}

pub(crate) struct DrawRequest {
    /// `None` draws depth and stencil only.
    pub color: Option<TargetSpec>,
    pub depth: Option<DepthSpec>,
    /// The area both targets cover.
    pub extent: vk::Extent2D,
    /// The front and back stencil state, when the stencil test is on.
    pub stencil: Option<(vk::StencilOpState, vk::StencilOpState)>,
    pub vertex: StageRequest,
    pub pixel: StageRequest,
    pub streams: Vec<VertexStream>,
    /// The index buffer's bytes; `None` draws vertices 0, 1, 2, ...
    pub indices: Option<(Vec<u8>, vk::IndexType)>,
    pub topology: vk::PrimitiveTopology,
    pub count: u32,
    pub instances: u32,
    /// Added to every vertex index.
    pub vertex_offset: i32,
    pub viewport: Viewport,
    pub scissor: Scissor,
    pub raster: Raster,
    pub blend: Blend,
    pub blend_factors: [vk::BlendFactor; 4],
    pub blend_functions: [vk::BlendOp; 2],
    pub blend_constants: [f32; 4],
    pub depth_test: DepthTest,
}
