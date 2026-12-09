//! One draw as the device executes it: everything read out of the registers and guest memory,
//! in the device's own terms.

use {ash::vk, std::sync::Arc};

use crate::model::descriptors::Texture;
use crate::model::pipeline_state::{DepthTest, Raster, Scissor, Viewport};
use crate::model::tiling::Surface;
use crate::services::kept::Shared;
pub(crate) use crate::services::platform::KeptTexture;
#[path = "stored_key.rs"]
mod stored_key;
pub(crate) use stored_key::StoredKey;
#[path = "target_spec.rs"]
mod target_spec;
pub(crate) use target_spec::{ColorSpec, DepthSpec, TargetSpec};
#[path = "table_request.rs"]
mod table_request;
// `tests/services` compiles this file without the renderer that makes changes.
#[allow(unused_imports)]
pub(crate) use table_request::{TableChange, TableEntry, TableKey, TableKind, TableUse};

/// One vertex attribute with the bytes of the buffer it is read from.
pub(crate) struct VertexStream {
    pub location: u32,
    pub format: vk::Format,
    pub stride: u32,
    pub offset: u32,
    pub per_instance: bool,
    pub bytes: StreamBytes,
}

/// A stream's bytes: read into a buffer of the read pool, or the write watch's kept bytes of
/// its range (READS.md (g)); a draw holds exactly what its look vouched for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum StreamBytes {
    Read(Vec<u8>),
    Kept(Arc<[u8]>),
}

impl std::ops::Deref for StreamBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Self::Read(bytes) => bytes,
            Self::Kept(bytes) => bytes,
        }
    }
}

impl From<Vec<u8>> for StreamBytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Read(bytes)
    }
}

/// What a texture in guest memory is, besides its bytes: two textures with the same key and the
/// same bytes are one device image. `biased`: UBNORM's channel bytes (`textures/biased.rs`).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct TextureKey {
    /// Where its bytes start, without the pipe and bank swizzle.
    pub address: u64,
    pub swizzle: u32,
    pub surface: Surface,
    pub volume: bool,
    /// A 1D image (or array): the device's image is 1D too, for a 1D view.
    pub line: bool,
    pub format: vk::Format,
    pub biased: Option<u8>,
}

/// The part of an image a descriptor shows, as the program's image type.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextureView {
    pub kind: vk::ImageViewType,
    pub channels: vk::ComponentMapping,
    /// The first level or layer, and how many.
    pub levels: (u32, u32),
    pub layers: (u32, u32),
}

/// A texture with its bytes as guest memory holds them now.
pub(crate) struct TextureSpec {
    pub key: TextureKey,
    pub view: TextureView,
    pub bytes: TextureBytes,
    /// The write watch's look made before `bytes` were read (READS.md (g)); none if unknown.
    pub stamp: Option<os::watch::Stamp>,
}

/// A texture's bytes: read for this draw, or those of a kept image that every one of them
/// matched when this draw read and compared them.
#[derive(Clone)]
pub(crate) enum TextureBytes {
    New(Vec<u8>),
    Kept(KeptTexture),
}

impl TextureBytes {
    pub fn bytes(&self) -> &[u8] {
        match self {
            Self::New(bytes) => bytes,
            Self::Kept(kept) => kept.bytes(),
        }
    }

    pub fn len(&self) -> usize {
        self.bytes().len()
    }
}

#[path = "sampler_request.rs"]
mod sampler_request;
pub(crate) use sampler_request::SamplerSpec;

#[path = "stored_request.rs"]
mod stored_request;
// `tests/services` compiles this file without the renderer that makes changes.
#[allow(unused_imports)]
pub(crate) use stored_request::{StoredBack, StoredImageSpec};
/// What a binding of a stage's descriptor set holds.
pub(crate) enum Bound {
    /// A buffer the program reads dwords from.
    Storage(Vec<u8>),
    /// A large buffer the program reads from guest memory itself: `0` is the host `base`'s
    /// address, `1` the offset into it and `2` the length, imported by `guest_import.rs`.
    Guest(usize, u64, u64),
    /// The block of draw words.
    Words(Vec<u8>),
    Texture(TextureSpec),
    /// A render target drawn earlier, by its guest address, as the descriptor shows it.
    Target(u64, Texture),
    /// An image a dispatch stored to, which the device keeps (`platform/render/stored.rs`),
    /// as the descriptor shows it (its channel selects, levels and layers).
    Stored(StoredKey, TextureView),
    /// An image this draw's pixel program stores to, bound as a storage image.
    StorageImage(StoredImageSpec),
    /// The Global Data Share: the device's one 64 KiB storage buffer, for a program that
    /// appends to or consumes it (`ds_append` in a draw, `translate/gds.rs`). The buffer is
    /// the one the dispatches use too (`DispatchState::gds_buffer`): the console has one GDS,
    /// not one for compute and one for draws, and the guest owns its contents.
    Gds(vk::Buffer),
    Sampler(SamplerSpec),
    /// A bindless table of T#s or S#s, kept on the device in a set of its own
    /// (`table_request.rs`): not a binding of the stage's set.
    Table(TableUse),
}

/// What `PSXRS_DIAG_DRAW_TRACE` prints of one stage: its program and its leading user words.
/// Kept only while the switch is on.
#[derive(Clone, Debug)]
pub(crate) struct StageTrace {
    pub hash: u64,
    pub user: Vec<u32>,
}

/// A stage's module and its descriptor set, by binding number.
pub(crate) struct StageRequest {
    pub spirv: Shared<u32>,
    pub bound: Vec<(u32, Bound)>,
    pub trace: Option<StageTrace>,
}

pub(crate) struct DrawRequest {
    /// The colour outputs, by export index, each to its own target; none draws depth and
    /// stencil only.
    pub colors: Vec<ColorSpec>,
    /// The targets this draw samples while it draws into them: the recorder sets this when
    /// the device has `VK_EXT_attachment_feedback_loop_layout`, and the device moves them into
    /// that layout (`render/targets.rs`).
    pub feedback: Vec<u64>,
    /// What a new depth target holds before its first draw, zeros if `None` (`gfx10/*_start.rs`).
    pub depth_start: Option<(f32, u32)>,
    pub depth: Option<DepthSpec>,
    /// The area both targets cover.
    pub extent: vk::Extent2D,
    /// The front and back stencil state, when the stencil test is on.
    pub stencil: Option<(vk::StencilOpState, vk::StencilOpState)>,
    pub vertex: StageRequest,
    /// `vertex` is a mesh program of this shape, drawn as `count` workgroups (`mesh.rs`).
    pub mesh: Option<shader::MeshShape>,
    /// Makes each triangle of a rectangle list a rectangle, all by the draw's end (`rectangles`).
    pub geometry: Option<Vec<u32>>,
    /// `None` runs no pixel program, in a draw that writes no colour.
    pub pixel: Option<StageRequest>,
    pub streams: Vec<VertexStream>,
    /// The index buffer's bytes, read or kept (S7c-4); `None` draws vertices 0, 1, 2, ...
    pub indices: Option<(StreamBytes, vk::IndexType)>,
    pub topology: vk::PrimitiveTopology,
    pub count: u32,
    pub instances: u32,
    /// Added to every vertex index, where the per-vertex streams start (`vertex_range.rs`).
    pub vertex_offset: i32,
    pub viewport: Viewport,
    pub scissor: Scissor,
    pub raster: Raster,
    pub blend_constants: [f32; 4],
    pub depth_test: DepthTest,
}
