use super::{BinaryOp, Domain, Input, Interpolation, LogicOp, TernaryOp, UnaryOp, WordPath};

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
    Sample {
        image: ValueId,
        sampler: ValueId,
        coordinates: [ValueId; 2],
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
    Image {
        descriptor: WordPath,
        short_descriptor: bool,
    },
    Sampler {
        descriptor: WordPath,
    },
}

impl ValueKind {
    /// The values this one reads, in operand order.
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Self::Unary { value, .. } | Self::LogicNot { value } => vec![*value],
            Self::Binary { left, right, .. }
            | Self::Compare { left, right, .. }
            | Self::Logic { left, right, .. } => vec![*left, *right],
            Self::Ternary { operands, .. } => operands.to_vec(),
            Self::Select {
                condition,
                if_true,
                if_false,
            } => vec![*condition, *if_true, *if_false],
            Self::Sample {
                image,
                sampler,
                coordinates,
            } => vec![*image, *sampler, coordinates[0], coordinates[1]],
            Self::Extract { vector, .. } => vec![*vector],
            Self::BufferWord { buffer, dword } => vec![*buffer, *dword],
            _ => Vec::new(),
        }
    }
}
