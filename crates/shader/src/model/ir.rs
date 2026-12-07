use super::{
    BinaryOp, Domain, FetchedWord, ImageShape, Input, Interpolation, LogicOp, SampleLevel,
    SampleOp, SubgroupOp, TernaryOp, UnaryOp, ValueId, WordPath,
};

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
    /// Dword `dword` from byte `bytes` on behind the pointer at `pointer`; the draw reads it.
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
    /// Lane 1 (lane 2 when `vertical`) minus lane 0 of `value`, as floats, for the whole quad.
    QuadDifference {
        value: ValueId,
        vertical: bool,
    },
    /// `s_quadmask` of a lane mask (bit `q`: a lane of the wave's quad `q` has its bit). Which
    /// quad a lane is in is the hardware's packing: never emitted; a program using it is refused.
    WaveQuads {
        mask: ValueId,
    },
    /// `value` in invocation `lane` of this invocation's subgroup (`Input::SubgroupLane`), as
    /// that lane has it (`translate/dpp.rs`); the whole subgroup computes it together.
    Shuffle {
        value: ValueId,
        lane: ValueId,
    },
    /// The first invocation of this subgroup whose lane bit holds, else 0 (`gfx10/lanes.rs`).
    FirstOn(ValueId),
    /// An operation over this subgroup's invocations that compute it (`gfx10/lanes/reduce.rs`).
    Subgroup(SubgroupOp, ValueId),
    /// A loop variable at the start of an iteration (`Program::loops`): a word or a lane bit.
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
    /// A filtered read (`op`: a texel, a gather or the level of detail), at as many float
    /// coordinates as the shape has; `compare` tests the texel against it (channel 0 gives
    /// the outcome); `offset` moves it by whole texels; `clamp` is its least level (`_cl`).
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
    /// The guest dword at byte address `[low, high]`, by the guest map (`constants::guest_map`).
    GuestWord([ValueId; 2]),
    /// A dword through a V# loaded at run time (`gfx10/guest/buffer.rs`): `GuestWord` when
    /// `inside`, else 0 unread; `unruled` stops the run (`guest_map::UNRULED`).
    GuestBufferWord {
        address: [ValueId; 2],
        inside: ValueId,
        unruled: ValueId,
    },
    /// Dword `dword` of the group's shared memory (LDS), or 0 past its end.
    SharedWord {
        dword: ValueId,
    },
    /// The word an update found (`Operation::Shared`, `AtomicTexel`, `DwordUpdate`).
    UpdateResult,
    /// A V#, T# or S#, named by where its first word lives.
    Buffer {
        descriptor: WordPath,
    },
    /// A V# built in registers from what the draw knows (user data, tables, constants, scalar
    /// arithmetic on them): the draw works it out (`built_descriptors`), so not operands.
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
    /// A T# the draw works out, as a `BuiltBuffer` (bindless tables too); the instruction's shape.
    BuiltImage {
        descriptor: [ValueId; 8],
        shape: ImageShape,
    },
    /// A T# each lane picks from a bindless table (`translate/gfx10/table_image.rs`): entry
    /// `index` of the T#s, 32 bytes each, in the memory of the V# whose words the draw works out
    /// from `table` (not operands, as `BuiltImage`'s). `index` is at most the count of whole
    /// T#s there, which names the null image the renderer binds after them.
    TableImage {
        table: [ValueId; 4],
        index: ValueId,
        shape: ImageShape,
    },
    Sampler {
        descriptor: WordPath,
    },
    /// An S# each lane picks from a bindless table, as `TableImage`: (table, index), 16 bytes.
    TableSampler([ValueId; 4], ValueId),
}
