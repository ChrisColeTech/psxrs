//! How an image is addressed: its shape, and which mip level a sample reads.

use super::ValueId;

/// The shape an image has for the instructions that address it. A cube is addressed as its
/// six faces, one layer each: the program computes the face and the face coordinates itself
/// (`v_cube*_f32`), so the draw binds a 2D-array view of it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ImageShape {
    /// 2D: two coordinates.
    Plane,
    /// A 2D array or the faces of a cube: two coordinates and a layer.
    Layers,
    /// 3D: three coordinates.
    Volume,
}

impl ImageShape {
    /// The shape of a T# type (word 3, bits 28 to 31): 2D, 3D, a cube or a 2D array.
    pub fn of_type(kind: u32) -> Option<Self> {
        match kind {
            9 => Some(Self::Plane),
            10 => Some(Self::Volume),
            11 | 13 => Some(Self::Layers),
            _ => None,
        }
    }

    /// How many address registers hold the coordinates.
    pub fn coordinates(self) -> usize {
        match self {
            Self::Plane => 2,
            Self::Layers | Self::Volume => 3,
        }
    }

    /// How many of the coordinates have a derivative: a layer has none.
    pub fn derivatives(self) -> usize {
        match self {
            Self::Plane | Self::Layers => 2,
            Self::Volume => 3,
        }
    }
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
