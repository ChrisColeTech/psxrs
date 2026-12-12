//! How the base console arranges a surface's elements (texels, or 4 x 4 blocks) in memory:
//! the tile mode, where each level and slice lies, and where an element is inside a slice.
//! Pure; every mode that is not built is refused by name.

mod address;
mod elements;
mod equations;
mod layout;
mod macro_tile;
mod mips;
mod rows;
mod swizzle;
mod write;

pub use layout::{Level, Surface, SurfaceLayout};
pub use swizzle::Swizzle;

use super::Error;
use crate::constants::tiling::*;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Arrangement {
    /// Rows; `aligned` pads the pitch and the slice.
    Linear { aligned: bool },
    /// Micro tiles in rows (1D).
    Micro,
    /// Micro tiles spread over pipes and banks (2D). A tile holding more than this many bytes
    /// is split across slices; `None` never splits one sample's tile.
    Macro { split: Option<u32> },
    /// The PS5's blocks, in this gfx10 swizzle mode (`swizzle`). A volume's are thick when
    /// the order is.
    Swizzled { mode: u32 },
}

/// The order of the elements inside a micro tile.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Order {
    Display,
    /// Also the depth order, which differs only between samples.
    Thin,
    Thick,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TileMode {
    pub arrangement: Arrangement,
    pub order: Order,
}

impl TileMode {
    /// The mode with this index: linear, 1D thin and thick, and 2D thin, for textures, render
    /// targets, depth and display buffers.
    pub fn from_index(index: u32) -> Result<Self, Error> {
        use Arrangement::{Linear, Macro, Micro};
        let (arrangement, order) = match index {
            LINEAR_ALIGNED => (Linear { aligned: true }, Order::Display),
            LINEAR_GENERAL => (Linear { aligned: false }, Order::Display),
            DEPTH_1D | THIN_1D => (Micro, Order::Thin),
            DISPLAY_1D => (Micro, Order::Display),
            THICK_1D => (Micro, Order::Thick),
            DISPLAY_2D => (Macro { split: None }, Order::Display),
            THIN_2D => (Macro { split: None }, Order::Thin),
            DEPTH_2D_64..=DEPTH_2D_1K => {
                let split = Some(64 << (index - DEPTH_2D_64));
                (Macro { split }, Order::Thin)
            }
            GFX10_SWIZZLES.. => {
                let mode = index - GFX10_SWIZZLES;
                (Arrangement::Swizzled { mode }, Order::Thin)
            }
            other => {
                return Err(Error::Unsupported(format!(
                    "tile mode {other} (partially resident, 3D or 2D thick)"
                )));
            }
        };
        Ok(Self { arrangement, order })
    }

    /// The slices one micro tile covers.
    pub fn thickness(self) -> u32 {
        match self.order {
            Order::Thick => THICK_SLICES,
            Order::Display | Order::Thin => 1,
        }
    }
}
