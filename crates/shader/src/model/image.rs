//! How an image is addressed: its shape, and which mip level a sample reads.

use super::{ValueId, ValueKind};

impl ValueKind {
    /// The shape of an image value, whether the draw supplies its T# or works it out.
    pub fn image_shape(&self) -> Option<ImageShape> {
        match self {
            Self::Image { shape, .. }
            | Self::BuiltImage { shape, .. }
            | Self::TableImage { shape, .. } => Some(*shape),
            _ => None,
        }
    }
}

/// The numbers an image's texels hold, from its T#'s number format: an image's texel type
/// has to be the bound view's (`OpImageWrite` of floats to an integer view is undefined).
/// Integer texels take the data registers' words as they are, and give their words; a fetch
/// of them and a sample of them both read them as integers (the console filters an integer
/// texture point-wise whatever the S# says).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum TexelNumber {
    #[default]
    Float,
    Unsigned,
    Signed,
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

/// An atomic update of a 32-bit texel or buffer dword (`old`) with a word (`data`). Each stays
/// atomic on the device; any order of a dispatch's atomics is one the console may run (the
/// lead's decision, 2026-12-05).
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
    /// `data`.
    Swap,
    /// `data` where `old` is `compare` (the data register after it), else `old`.
    CompareSwap {
        compare: ValueId,
    },
    /// 0 where `old >= data`, else `old + 1` (unsigned).
    Increment,
    /// `data` where `old` is 0 or above `data`, else `old - 1` (unsigned).
    Decrement,
    /// The smaller or larger float, -0 below +0; a NaN loses to a number, and a signaling
    /// NaN is kept quieted (reference-matched: rps5e `ps5gpu/src/shader/memory.rs:4217`).
    FloatMin,
    FloatMax,
}

impl TexelAtomic {
    /// The word a compare-swap compares with.
    pub fn compare(self) -> Option<ValueId> {
        match self {
            Self::CompareSwap { compare } => Some(compare),
            _ => None,
        }
    }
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
