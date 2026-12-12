use super::{ValueId, ValueKind};

impl ValueKind {
    /// Whether this reads guest memory by address, through the guest map.
    pub fn reads_guest(&self) -> bool {
        matches!(self, Self::GuestWord(_) | Self::GuestBufferWord { .. })
    }

    /// The values this one reads, in operand order.
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Self::Unary { value, .. }
            | Self::LogicNot { value }
            | Self::QuadLane { value, .. }
            | Self::QuadDifference { value, .. } => vec![*value],
            Self::WaveQuads { mask } => vec![*mask],
            Self::PointerWord { bytes, .. } => vec![*bytes],
            Self::Shuffle { value, lane } => vec![*value, *lane],
            Self::Binary { left, right, .. }
            | Self::Compare { left, right, .. }
            | Self::Logic { left, right, .. } => vec![*left, *right],
            Self::Ternary { operands, .. } => operands.to_vec(),
            Self::Double(_, words, _) => words.to_vec(),
            Self::Select {
                condition,
                if_true,
                if_false,
            } => vec![*condition, *if_true, *if_false],
            Self::Sample {
                image,
                sampler,
                coordinates,
                level,
                compare,
                clamp,
                ..
            } => [*image, *sampler]
                .into_iter()
                .chain(coordinates.iter().copied())
                .chain(level.operands())
                .chain(*compare)
                .chain(*clamp)
                .collect(),
            Self::Texel {
                image,
                coordinates,
                lod,
            } => std::iter::once(*image)
                .chain(coordinates.iter().copied())
                .chain(*lod)
                .collect(),
            Self::Extract { vector, .. } | Self::SharedWord { dword: vector } => vec![*vector],
            Self::BufferWord { buffer, dword } => vec![*buffer, *dword],
            Self::GuestWord(address) => address.to_vec(),
            Self::GuestBufferWord {
                address: [low, high],
                inside,
                unruled,
            } => vec![*low, *high, *inside, *unruled],
            Self::FirstOn(on)
            | Self::Subgroup(_, on)
            | Self::TableImage { index: on, .. }
            | Self::TableSampler(_, on) => {
                vec![*on]
            }
            Self::FirstLaneWave(value, on) => vec![*value, *on],
            Self::WaveMask(on, _) => vec![*on],
            Self::ImageInfo { image, lod, .. } => vec![*image, *lod],
            _ => Vec::new(),
        }
    }
}
