use super::{BinaryOp, Error, UnaryOp};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ValueId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValueType {
    /// A 32-bit register word; the consuming operation decides how the bits are read.
    U32,
    /// Four floats, the result of an image sample.
    Vector4,
    Buffer,
    Image,
    Sampler,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Interpolation {
    PerspectiveSample,
    PerspectiveCenter,
    PerspectiveCentroid,
    LinearSample,
    LinearCenter,
    LinearCentroid,
}

/// Values the hardware loads into registers before the first instruction.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Input {
    VertexId,
    /// Compute thread id inside its group; component 0, 1 or 2.
    ThreadId(u8),
    /// One of the two barycentric weights (component 0 is I, 1 is J).
    Barycentric {
        mode: Interpolation,
        component: u8,
    },
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum ValueKind {
    Constant(u32),
    Input(Input),
    /// A user-data SGPR as the draw call set it.
    UserData(u8),
    Unary {
        op: UnaryOp,
        value: ValueId,
    },
    Binary {
        op: BinaryOp,
        left: ValueId,
        right: ValueId,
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
    UserBuffer {
        sgpr_base: u8,
    },
    UserImage {
        sgpr_base: u8,
        short_descriptor: bool,
    },
    UserSampler {
        sgpr_base: u8,
    },
}

impl ValueKind {
    /// The values this one reads, in operand order.
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Self::Unary { value, .. } => vec![*value],
            Self::Binary { left, right, .. } => vec![*left, *right],
            Self::Sample {
                image,
                sampler,
                coordinates,
            } => vec![*image, *sampler, coordinates[0], coordinates[1]],
            Self::Extract { vector, .. } => vec![*vector],
            _ => Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Value {
    pub ty: ValueType,
    pub kind: ValueKind,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ExportTarget {
    RenderTarget(u8),
    Position(u8),
    Parameter(u8),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Operation {
    StoreDword {
        resource: ValueId,
        byte_offset: ValueId,
        value: ValueId,
    },
    /// Channels the instruction's enable mask leaves out are `None`.
    Export {
        target: ExportTarget,
        values: [Option<ValueId>; 4],
    },
    End,
}

impl Operation {
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Self::StoreDword {
                resource,
                byte_offset,
                value,
            } => vec![*resource, *byte_offset, *value],
            Self::Export { values, .. } => values.iter().flatten().copied().collect(),
            Self::End => Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Program {
    pub values: Vec<Value>,
    pub block: Vec<Operation>,
}

impl Program {
    pub(crate) fn add_value(&mut self, ty: ValueType, kind: ValueKind) -> Result<ValueId, Error> {
        let index = u32::try_from(self.values.len())
            .map_err(|_| Error::InvalidIr("value arena exceeds u32 indices".into()))?;
        self.values.push(Value { ty, kind });
        Ok(ValueId(index))
    }

    pub fn value(&self, id: ValueId) -> Result<&Value, Error> {
        self.values
            .get(id.0 as usize)
            .ok_or_else(|| Error::InvalidIr(format!("value {} is outside the arena", id.0)))
    }
}
