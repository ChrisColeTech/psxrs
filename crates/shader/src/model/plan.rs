use super::{ImageShape, Program, ShaderRegisters, ValueId, VertexInput, WordPath};

/// `count` descriptor words at `location` when the caller supplied them, zero-extended to `N`.
pub(crate) fn descriptor<const N: usize>(
    registers: &ShaderRegisters,
    location: &WordPath,
    count: usize,
) -> Option<[u32; N]> {
    let words = registers.words(location, count)?;
    let mut descriptor = [0; N];
    for (slot, word) in descriptor.iter_mut().zip(words) {
        *slot = *word;
    }
    Some(descriptor)
}

/// A V#. `descriptor` holds its words when the caller supplied them: inline user data always,
/// a table only when `ShaderRegisters::tables` covers it. Otherwise the draw reads them at
/// `location`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BufferResource {
    pub value: ValueId,
    pub location: WordPath,
    /// The program stores dwords to it (`Operation::StoreDword`), so a draw binds guest
    /// memory itself instead of a copy (`renderer/bound.rs`).
    pub stored: bool,
    pub descriptor: Option<[u32; 4]>,
    pub descriptor_set: u32,
    pub binding: u32,
}

/// A T#. A short (128-bit) descriptor leaves the upper four words zero.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImageResource {
    pub value: ValueId,
    pub location: WordPath,
    pub short_descriptor: bool,
    /// The shape the module declares, which is the view the draw binds.
    pub shape: ImageShape,
    /// The program stores texels to it (`Operation::StoreTexel`), so a draw binds it as a
    /// storage image and writes it back (`renderer/bound.rs`, `docs/waves/M7.md` §20).
    pub stored: bool,
    /// Every read of it is a texel load at the pixel's own position (`own_pixel.rs`): a draw
    /// that draws into it may read the attachment itself (`ShaderRegisters::fetched`).
    pub own_pixel: bool,
    pub descriptor: Option<[u32; 8]>,
    pub descriptor_set: u32,
    pub binding: u32,
}

/// An S#.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SamplerResource {
    pub value: ValueId,
    pub location: WordPath,
    pub descriptor: Option<[u32; 4]>,
    pub descriptor_set: u32,
    pub binding: u32,
}

/// A user-data or table word the program computes with. The draw copies it into the word
/// block at `index`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DrawWord {
    pub location: WordPath,
    pub index: u32,
}

/// A formatted load's memory. The draw binds the bytes its `FetchedBuffer` reaches, and
/// stores its words in the word block from `first_word` on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FetchedResource {
    pub value: ValueId,
    /// The load's place in `FetchPlan::evaluate`'s list.
    pub load: u32,
    pub descriptor_set: u32,
    pub binding: u32,
    pub first_word: u32,
}

/// A V# or S# the program builds in registers: the draw evaluates `descriptor`'s values
/// (`CompiledShader::built_descriptors`) and binds the memory or the sampler it describes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuiltResource {
    pub value: ValueId,
    /// An S#, not a V#.
    pub sampler: bool,
    pub descriptor: [ValueId; 4],
    pub descriptor_set: u32,
    pub binding: u32,
}

/// A T# the draw works out (`ValueKind::BuiltImage`): the draw evaluates `descriptor`'s values
/// (`CompiledShader::built_images`) and binds the image it describes, in `shape`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuiltImageResource {
    pub value: ValueId,
    pub descriptor: [ValueId; 8],
    pub shape: ImageShape,
    pub descriptor_set: u32,
    pub binding: u32,
}

/// A bindless table of T#s (`ValueKind::TableImage`): the draw evaluates `table`'s values
/// (`CompiledShader::table_descriptors`) to the V# of the table, and binds each whole T# in
/// its memory, then the null image, as one array of images in `shape`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableImageResource {
    pub value: ValueId,
    pub table: [ValueId; 4],
    pub shape: ImageShape,
    pub descriptor_set: u32,
    pub binding: u32,
}

/// A bindless table of S#s (`ValueKind::TableSampler`): the draw evaluates `table`'s values
/// (`CompiledShader::sampler_table_descriptors`) to the V# of the table, and binds each whole
/// S# in its memory (16 bytes each), then a sampler of zeros, as one array of samplers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableSamplerResource {
    pub value: ValueId,
    pub table: [ValueId; 4],
    pub descriptor_set: u32,
    pub binding: u32,
}

/// Bindings are assigned in one descriptor set: buffers, then images, then samplers, each
/// group ordered by location, then formatted loads in program order, then built V#s and S#s
/// in program order, then built T#s in program order, then the word block when there are any
/// words: the draw words, then each formatted load's.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ResourcePlan {
    pub buffers: Vec<BufferResource>,
    pub images: Vec<ImageResource>,
    pub samplers: Vec<SamplerResource>,
    pub fetched: Vec<FetchedResource>,
    pub built: Vec<BuiltResource>,
    pub built_images: Vec<BuiltImageResource>,
    /// After the built T#s, in program order.
    pub table_images: Vec<TableImageResource>,
    /// After the tables of T#s, in program order.
    pub table_samplers: Vec<TableSamplerResource>,
    pub words: Vec<DrawWord>,
    pub words_binding: Option<u32>,
    /// The guest map's binding (`constants::guest_map`), after every other, when the module
    /// reads guest memory through pointers in VGPRs (`ValueKind::GuestWord`).
    pub guest_map: Option<u32>,
    /// Where the word block holds a dispatch's size in threads, as three words (x, y, z),
    /// when the dispatch may end inside a group. They come after every other word.
    pub thread_limits: Option<u32>,
    /// Where a dispatch's word block holds one word per buffer in `buffers`, in that order:
    /// the bytes its binding starts before the V#'s base (a multiple of 4; 0 unless the runner
    /// binds it aligned down, `gpu` `wave_lane_places.rs`). After every other word.
    /// reference-matched: shadPS4 `video_core/renderer_vulkan/vk_rasterizer.cpp:872-879`.
    pub offsets: Option<u32>,
    /// The vertex input locations the compiled module declares.
    pub vertex_inputs: Vec<VertexInput>,
    /// Where each gfx7 untyped load's V# is, in program order: the draw reads word 3 of each
    /// for `ShaderRegisters::untyped_formats`.
    pub untyped: Vec<WordPath>,
}

impl ResourcePlan {
    /// The Global Data Share's binding, one after the guest map, when a module uses it
    /// (`Operation::Shared { gds }`): one storage buffer, kept across dispatches.
    pub fn gds_binding(&self, uses_gds: bool) -> Option<u32> {
        if !uses_gds {
            return None;
        }
        let bindings = self.buffers.len()
            + self.images.len()
            + self.samplers.len()
            + self.fetched.len()
            + self.built.len()
            + self.built_images.len()
            + self.table_images.len()
            + self.table_samplers.len();
        let after =
            usize::from(self.words_binding.is_some()) + usize::from(self.guest_map.is_some());
        u32::try_from(bindings + after).ok()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompiledShader {
    pub ir: Program,
    pub constants: Vec<(ValueId, u32)>,
    pub resources: ResourcePlan,
    pub spirv: Vec<u32>,
    /// A compute module's two halves, or why it stays one dispatch (`passes/cut.rs`).
    pub cut: Result<super::CutForms, String>,
}
