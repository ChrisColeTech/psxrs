use super::user_reads::UserReads;
use super::{
    BufferShape, DispatchEntry, FetchAttribute, ImageShape, MeshShape, StoreOrder, TexelNumber,
    UntypedFormat, WordPath,
};
use crate::constants::gfx10::GEOMETRY_USER_SGPR;
use crate::constants::{SLICE_WAVE_SIZE, SLICE_WORKGROUP_SIZE};

pub use super::generation::Generation;
use crate::constants::COLOR_IN_ORDER;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShaderStage {
    Vertex,
    Pixel,
    Compute,
    /// A gfx10 fast-launch primitive program, as a Vulkan mesh shader (`MeshShape`).
    Mesh,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShaderRegisters {
    pub user_sgprs: Vec<u32>,
    pub workgroup_size: [u32; 3],
    /// What a compute program starts with. `None` is three thread numbers and no group
    /// number, for runs with no dispatch registers.
    pub dispatch: Option<DispatchEntry>,
    pub wave_size: u32,
    /// `SPI_PS_INPUT_ENA`: which inputs the hardware loads into a pixel shader's first VGPRs.
    pub ps_input_enable: u32,
    /// `SPI_SHADER_COL_FORMAT`, which a gfx10 colour export is read by. A gfx7 compressed
    /// export is of normalized integers where it says so, and of 16-bit floats otherwise.
    pub color_formats: u32,
    /// For each gfx7 colour target, which program channel each of the device format's
    /// channels takes: a target whose component swap the device has no format for is drawn in
    /// the plain order with the channels moved (`[2, 1, 0, 3]` for B, G, R, A in memory).
    pub color_orders: [[u8; 4]; 8],
    /// `SPI_SHADER_Z_FORMAT` and `DB_SHADER_CONTROL`, which a gfx10 depth export (`exp mrtz`)
    /// is read by. A program that exports depth is refused without them.
    pub depth_export: Option<(u32, u32)>,
    /// Whether the device has Vulkan's `shaderSignedZeroInfNanPreserveFloat32`. A graphics
    /// module then declares that mode, without which a driver may compile as if there were
    /// no NaN, infinity or -0.0. A module that declares it is invalid on any other device.
    /// `None` is what the modules did before this was an input: on for gfx10, off for gfx7.
    pub preserves_special_floats: Option<bool>,
    /// The device's compiler rounds each float operation alone but for a product and sum in
    /// one expression (MoltenVK with Metal's safe math, docs/waves/F1.md): no float result
    /// then carries `NoContraction`, which MoltenVK keeps only by an unoptimised call per
    /// operation, and a product is `fma(l, r, -0.0)`. Without it each result is decorated.
    pub rounds_each_operation: bool,
    /// The device has `shaderFloat64`: the lane path translates gfx7's `v_*_f64` forms to SPIR-V
    /// doubles (`ValueKind::Double`); without it they are refused by name.
    pub doubles: bool,
    /// `PA_CL_VS_OUT_CNTL`, which says what a gfx10 vertex program's second position export
    /// holds. The draw's own value replaces the program's when they differ.
    pub position_control: u32,
    /// How many layers the view of the draw's target has. A gfx10 vertex program that exports
    /// a layer is refused without it.
    pub target_layers: Option<u32>,
    /// The class of the primitives the draw rasterizes, as the pixel ancillary input reports
    /// it: 0 points, 1 lines, 2 triangles, 3 rectangles. A program that reads that input is
    /// refused without it.
    pub primitive_class: Option<u32>,
    /// Whether the draw runs the pixel program once per sample (`PS_ITER_SAMPLE`), which puts
    /// the sample's number in the ancillary input; a program that reads it needs it.
    pub per_sample: Option<bool>,
    /// Descriptor words the caller read from the tables user data points to: the location of
    /// the first word and the words from there.
    pub tables: Vec<(WordPath, Vec<u32>)>,
    /// For runs with no draw call, where the user data is made up: every T# is taken to be a
    /// 2D image, whatever its words say; an instruction that addresses layers (`da`, or a cube
    /// face number as third coordinate) makes it a 2D array instead.
    pub assume_2d_images: bool,
    /// What the fetch shader a vertex program calls leaves in registers.
    pub fetch: Vec<FetchAttribute>,
    /// The shape of each formatted load's V# (gfx10), in program order. `FetchPlan` works
    /// them out for a draw. A load whose shape is missing is refused.
    pub buffer_shapes: Vec<BufferShape>,
    /// The format of each gfx7 untyped load (`buffer_load_format_*`), in program order, from
    /// its V#. A load without one is refused, unless `untyped_planning` stands in for it.
    pub untyped_formats: Vec<UntypedFormat>,
    /// A first compile that learns where the untyped loads' V#s are (`UntypedFormat::PLANNING`).
    pub untyped_planning: bool,
    /// The numbers the texels of each image a dispatch stores to or fetches from hold, by
    /// binding; a binding not listed holds floats. The dispatch reads them from its T#s and
    /// compiles again when they differ.
    pub texel_numbers: Vec<(u32, TexelNumber)>,
    /// A wave-model image's shape by binding, from its T#'s type, where it isn't the one its
    /// instructions say (`da`): a cube is addressed as layers without it. Supplied with the
    /// second compile, as `texel_numbers` are.
    pub image_shapes: Vec<(u32, ImageShape)>,
    /// Where a stored image's view puts each of the program's channels, by binding, where it
    /// isn't in order (`store_order.rs`): a storage view has no channel selects of its own.
    pub store_orders: Vec<(u32, StoreOrder)>,
    /// The bindings of the samplers whose S# forces sRGB decoding (`FORCE_DEGAMMA`), and of
    /// the images whose views decode already (`backend/spirv/image_degamma.rs`).
    pub degamma: Vec<u32>,
    /// What each formatted store through a V# in a table stores for, by the store's
    /// byte offset: the V#'s swizzle bit and fourth word (`BuiltFormat::words`). A store not
    /// listed is compiled for words of 0; the dispatch works its V# out and compiles again
    /// when they differ.
    pub store_formats: Vec<(usize, [u32; 2])>,
    /// Dwords each buffer binding is known to hold: a constant load below them is unguarded.
    pub buffer_dwords: Vec<(u32, u32)>,
    /// A mesh program's workgroup and output limits; `Some` exactly for `ShaderStage::Mesh`.
    pub mesh: Option<MeshShape>,
    /// A gfx7 vertex program's two instance step rates (`VGT_INSTANCE_STEP_RATE_0/1`): v1 and
    /// v2 read the instance index divided by them, 0 without one.
    pub vertex_step_rates: [u32; 2],
    /// A pixel program whose MRT0 and MRT1 exports are target 0's two blend sources: both are
    /// declared at location 0, with indices 0 and 1 (dual-source blending).
    pub dual_source: bool,
    /// A pixel or vertex program's scalars keep the lane's view (`compile`'s second try, when
    /// the wave's view needs a vote in a program that reads other lanes).
    pub lane_scalars: bool,
    /// Which user words a compile has looked at (`user_reads.rs`), by the binary and its clones.
    pub user_reads: UserReads,
}

impl ShaderRegisters {
    pub fn graphics(user_sgprs: Vec<u32>, ps_input_enable: u32) -> Self {
        Self {
            ps_input_enable,
            ..Self::compute(user_sgprs)
        }
    }

    pub fn compute(user_sgprs: Vec<u32>) -> Self {
        Self {
            user_sgprs,
            workgroup_size: SLICE_WORKGROUP_SIZE,
            dispatch: None,
            wave_size: SLICE_WAVE_SIZE,
            ps_input_enable: 0,
            color_formats: 0,
            color_orders: [COLOR_IN_ORDER; 8],
            depth_export: None,
            preserves_special_floats: None,
            rounds_each_operation: false,
            doubles: false,
            position_control: 0,
            target_layers: None,
            primitive_class: None,
            per_sample: None,
            tables: Vec::new(),
            assume_2d_images: false,
            fetch: Vec::new(),
            buffer_shapes: Vec::new(),
            untyped_formats: Vec::new(),
            untyped_planning: false,
            texel_numbers: Vec::new(),
            image_shapes: Vec::new(),
            store_orders: Vec::new(),
            degamma: Vec::new(),
            store_formats: Vec::new(),
            buffer_dwords: Vec::new(),
            mesh: None,
            lane_scalars: false,
            vertex_step_rates: [0; 2],
            dual_source: false,
            user_reads: UserReads::default(),
        }
    }
}

pub use super::embedded_program::EmbeddedProgram;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShaderBinary {
    pub generation: Generation,
    pub stage: ShaderStage,
    pub code: Vec<u8>,
    pub registers: ShaderRegisters,
}

impl ShaderBinary {
    /// The SGPR that holds the first word of user data. A gfx10 vertex program runs in a
    /// merged stage, whose first eight SGPRs the hardware fills.
    pub(crate) fn first_user_sgpr(&self) -> u8 {
        match (self.generation, self.stage) {
            (Generation::Gfx10, ShaderStage::Vertex | ShaderStage::Mesh) => GEOMETRY_USER_SGPR,
            _ => 0,
        }
    }

    /// Whether a refusal is tried again with the lane's view of scalars (`lane_view`): a gfx10
    /// pixel or vertex program the wave's view refuses (a vote in a program that reads other
    /// lanes, the quads or whole-quad mode it makes a scalar depend on). The refusal of scalars
    /// the wave may hold otherwise checks that view; the first reason stands when it fails.
    pub(crate) fn second_try(&self) -> bool {
        let graphics = matches!(self.stage, ShaderStage::Pixel | ShaderStage::Vertex);
        graphics && self.generation == Generation::Gfx10 && !self.registers.lane_scalars
    }

    pub(crate) fn lane_view(&self) -> Self {
        let mut lane = self.clone();
        lane.registers.lane_scalars = true;
        lane
    }
}
