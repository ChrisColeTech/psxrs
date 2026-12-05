use super::{
    BinaryOp, Domain, ImageShape, Input, Interpolation, LogicOp, SampleLevel, SampleOp, TernaryOp,
    UnaryOp, WordPath,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ValueId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValueType {
    /// A 32-bit register word; the consuming operation decides how the bits are read.
    U32,
    /// One lane's bit of a 64-lane mask (VCC, EXEC, a saved mask), or SCC.
    Bool,
    /// Four floats, the result of an image sample.
    Vector4,
    Buffer,
    Image,
    Sampler,
}

/// The words a draw supplies for each formatted load, in the order they are stored in.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FetchedWord {
    /// How many bytes into its binding the buffer starts.
    Start,
    /// From the V#.
    Stride,
    Records,
}

impl FetchedWord {
    /// How many there are.
    pub const COUNT: usize = 3;
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum ValueKind {
    Constant(u32),
    /// A lane bit known when translating.
    Flag(bool),
    Input(Input),
    /// A user-data SGPR as the draw call set it.
    UserData(u8),
    /// A word behind a pointer the draw call put in user data (`s_load_dword*`).
    TableWord(WordPath),
    /// Dword `dword` from byte offset `bytes` on behind the pointer at `pointer`. Only the
    /// draw reads it, to work out a V# (`FetchPlan`).
    PointerWord {
        pointer: WordPath,
        bytes: ValueId,
        dword: u8,
    },
    /// The memory formatted load `load` reads. Its V# is `Program::formatted`'s, which the
    /// draw evaluates: no lane computes it, so those values are not operands here.
    FetchedBuffer {
        load: u32,
    },
    /// What the draw supplies for formatted load `load`.
    FetchedWord {
        load: u32,
        word: FetchedWord,
    },
    Unary {
        op: UnaryOp,
        value: ValueId,
    },
    Binary {
        op: BinaryOp,
        left: ValueId,
        right: ValueId,
    },
    Ternary {
        op: TernaryOp,
        operands: [ValueId; 3],
    },
    /// `mask` picks the outcomes that give true: bit 0 less, bit 1 equal, bit 2 greater, and
    /// for floats bit 3 unordered. This is the hardware's own numbering of its compares.
    Compare {
        domain: Domain,
        mask: u8,
        left: ValueId,
        right: ValueId,
    },
    Logic {
        op: LogicOp,
        left: ValueId,
        right: ValueId,
    },
    LogicNot {
        value: ValueId,
    },
    /// Both arms have the same type, words or lane bits.
    Select {
        condition: ValueId,
        if_true: ValueId,
        if_false: ValueId,
    },
    /// What `value` holds in lane `lane` of this pixel's 2x2 quad (0 top left, 1 right of
    /// it, 2 below it): a `ds_swizzle_b32` broadcast. Only a `QuadDifference` is emitted.
    QuadLane {
        value: ValueId,
        lane: u8,
    },
    /// Lane 1 minus lane 0 of `value` (or lane 2 minus lane 0 when `vertical`), as floats:
    /// one difference for the whole quad.
    QuadDifference {
        value: ValueId,
        vertical: bool,
    },
    /// What a loop variable holds at the start of an iteration (`Program::loops` says which
    /// values feed it). A word or a lane bit.
    Carried,
    /// `v_interp_p1_f32`: the half-evaluated channel only its `p2` partner may consume.
    InterpolationSetup {
        index: u8,
        channel: u8,
        mode: Interpolation,
    },
    /// One channel of a pixel-shader input attribute, interpolated.
    Attribute {
        index: u8,
        channel: u8,
        mode: Interpolation,
    },
    /// A filtered read: as many float coordinates as the image's shape has. With `compare`
    /// the texel is tested against that reference first and channel 0 holds the outcome.
    /// `offset` moves the read by whole texels, one count per coordinate. `op` says what the
    /// read gives: a filtered texel, a gather, or the level of detail. `clamp` is the smallest
    /// level the read may use (`_cl`, a float).
    Sample {
        op: SampleOp,
        image: ValueId,
        sampler: ValueId,
        coordinates: Vec<ValueId>,
        level: SampleLevel,
        compare: Option<ValueId>,
        offset: Option<[i8; 3]>,
        clamp: Option<ValueId>,
    },
    /// One texel by its integer coordinates (`image_load`), from mip `lod` or from mip 0.
    Texel {
        image: ValueId,
        coordinates: Vec<ValueId>,
        lod: Option<ValueId>,
    },
    /// One integer `image_get_resinfo` gives: the width, height or depth (components 0-2)
    /// of mip `lod`, or the number of mip levels (component 3).
    ImageInfo {
        image: ValueId,
        lod: ValueId,
        component: u8,
    },
    Extract {
        vector: ValueId,
        component: u8,
    },
    /// One channel of entry `attribute` of the fetch shader's table, as the draw's vertex
    /// input state delivers it.
    VertexInput {
        attribute: u8,
        channel: u8,
    },
    /// Dword `dword` of the memory a V# describes.
    BufferWord {
        buffer: ValueId,
        dword: ValueId,
    },
    /// A V#, T# or S#, named by where its first word lives.
    Buffer {
        descriptor: WordPath,
    },
    /// A V# the program builds in registers from what the draw knows (user data, tables,
    /// constants and scalar arithmetic on them). The draw works its words out
    /// (`CompiledShader::built_descriptors`): no lane computes them, so they are not operands.
    BuiltBuffer {
        descriptor: [ValueId; 4],
    },
    /// An S# the program builds in registers, as `BuiltBuffer` is built.
    BuiltSampler {
        descriptor: [ValueId; 4],
    },
    Image {
        descriptor: WordPath,
        short_descriptor: bool,
        shape: ImageShape,
    },
    /// A T# whose eight words the draw works out, as `BuiltBuffer`'s: built in registers, or
    /// loaded from a constant buffer at an offset the draw knows (`s_buffer_load_dwordx8`
    /// with a register offset, as bindless tables are read). The shape is the instruction's.
    BuiltImage {
        descriptor: [ValueId; 8],
        shape: ImageShape,
    },
    Sampler {
        descriptor: WordPath,
    },
}
