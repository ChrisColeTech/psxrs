//! How an image is addressed: its shape, and which mip level a sample reads.

use super::{ValueId, ValueKind};

impl ValueKind {
    /// The shape of an image value, whether the draw supplies its T# or works it out.
    pub fn image_shape(&self) -> Option<ImageShape> {
        match self {
            Self::Image { shape, .. } | Self::BuiltImage { shape, .. } => Some(*shape),
            _ => None,
        }
    }
}

/// The shape an image has for the instructions that address it. A cube is addressed as its
/// six faces, one layer each: the program computes the face and the face coordinates itself
/// (`v_cube*_f32`), so the draw binds a 2D-array view of it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ImageShape {
    /// 1D: one coordinate.
    Line,
    /// A 1D array: one coordinate and a layer.
    LineLayers,
    /// 2D: two coordinates.
    Plane,
    /// A 2D array or the faces of a cube: two coordinates and a layer.
    Layers,
    /// 3D: three coordinates.
    Volume,
}

impl ImageShape {
    /// The shape of a T# type (word 3, bits 28 to 31): 1D, 2D, 3D, a cube, a 1D array or a
    /// 2D array.
    pub fn of_type(kind: u32) -> Option<Self> {
        match kind {
            8 => Some(Self::Line),
            9 => Some(Self::Plane),
            10 => Some(Self::Volume),
            11 | 13 => Some(Self::Layers),
            12 => Some(Self::LineLayers),
            _ => None,
        }
    }

    /// How many address registers hold the coordinates.
    pub fn coordinates(self) -> usize {
        match self {
            Self::Line => 1,
            Self::LineLayers | Self::Plane => 2,
            Self::Layers | Self::Volume => 3,
        }
    }

    /// How many of the coordinates have a derivative: a layer has none.
    pub fn derivatives(self) -> usize {
        match self {
            Self::Line | Self::LineLayers => 1,
            Self::Plane | Self::Layers => 2,
            Self::Volume => 3,
        }
    }

    /// Whether the last coordinate is a layer.
    pub fn arrayed(self) -> bool {
        matches!(self, Self::LineLayers | Self::Layers)
    }
}

/// An image atomic whose outcome doesn't depend on the order threads run it in: each
/// combines a 32-bit texel with a word.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TexelAtomic {
    Add,
    Subtract,
    SignedMin,
    UnsignedMin,
    SignedMax,
    UnsignedMax,
    And,
    Or,
    Xor,
}

/// What a sample gives.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SampleOp {
    /// The filtered texel; with a compare, the filtered outcome in channel 0.
    Filter,
    /// Channel 0 to 3 of each of the four texels a bilinear filter reads, from level 0, in
    /// the order (0, 1), (1, 1), (1, 0), (0, 0) (`image_gather4`).
    Gather(u8),
    /// Channel 0 the mip level the sample would read, clamped as the sampler clamps it;
    /// channel 1 the level the derivatives give, unclamped (`image_get_lod`).
    Lod,
}

/// Which mip level a sample reads.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum SampleLevel {
    /// From the screen-space derivatives of the coordinates; a pixel shader only.
    Implicit,
    /// As `Implicit`, plus a float bias.
    Bias(ValueId),
    /// The float level given.
    Lod(ValueId),
    /// Level 0.
    Zero,
    /// From the derivatives given: every coordinate's horizontal one, then the vertical ones.
    Gradient {
        horizontal: Vec<ValueId>,
        vertical: Vec<ValueId>,
    },
}

impl SampleLevel {
    /// The values the level reads, in address order.
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Self::Implicit | Self::Zero => Vec::new(),
            Self::Bias(value) | Self::Lod(value) => vec![*value],
            Self::Gradient {
                horizontal,
                vertical,
            } => horizontal.iter().chain(vertical).copied().collect(),
        }
    }
}
