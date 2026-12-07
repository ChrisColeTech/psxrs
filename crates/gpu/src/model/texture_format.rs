//! What a T#'s data format says about memory, and the surface a T# describes.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pixel_format.h:14-64` (the numbers),
//! `resource.h:202-217` (a volume's depth, an array's layers, a cube's count of six faces).

use super::Error;
use super::descriptors::Texture;
use super::tiling::{Arrangement, Order, Surface, TileMode};
use crate::constants::tiling::*;

/// The bytes of one element and the texels on its side (4 for block-compressed formats).
pub fn element(data_format: u32) -> Option<(u32, u32)> {
    match data_format {
        1 => Some((1, 1)),
        2 | 3 | 16 => Some((2, 1)),
        4..=6 | 9 | 10 | 34 => Some((4, 1)),
        11 | 12 => Some((8, 1)),
        14 => Some((16, 1)),
        35 | 38 => Some((8, 4)),
        36 | 37 | 39..=41 => Some((16, 4)),
        _ => None,
    }
}

impl Texture {
    /// The surface in memory; what is not built is refused by name.
    pub fn surface(&self) -> Result<Surface, Error> {
        let at = self.address;
        let refuse = |what: String| Err(Error::Unsupported(format!("{what} at {at:#x}")));
        if self.neo {
            return refuse("a texture in a PS4 Pro layout".to_owned());
        }
        let (depth, layers) = match self.kind {
            IMAGE_1D | IMAGE_2D | IMAGE_1D_ARRAY | IMAGE_2D_ARRAY => (1, self.depth),
            IMAGE_3D => (self.depth, 1),
            IMAGE_CUBE => (1, self.depth * CUBE_FACES),
            other => return refuse(format!("a texture of type {other}")),
        };
        let Some((element_bytes, block)) = element(self.data_format) else {
            return refuse(format!("a texture of data format {}", self.data_format));
        };
        let mut mode = TileMode::from_index(self.tile_mode)
            .map_err(|error| Error::Unsupported(format!("a texture at {at:#x}: {error}")))?;
        // A PS5 volume's blocks are thick (`tiling::Swizzle`), except in the modes whose
        // volumes are arrays of thin slices: linear, depth and render.
        if let Arrangement::Swizzled { mode: swizzle } = mode.arrangement
            && self.kind == IMAGE_3D
            && swizzle != GFX10_LINEAR
            && !GFX10_THIN_VOLUMES.contains(&swizzle)
        {
            mode.order = Order::Thick;
        }
        // A PS5 T#'s MAX_MIP may be past the levels its size holds (a 512-texel image saying
        // 12): the surface has the levels down to one texel, and the sampler clamps to them.
        let largest = self.width.max(self.height).max(depth);
        let held = largest.checked_ilog2().map_or(1, |most| most + 1);
        Ok(Surface {
            mode,
            element_bytes,
            block,
            width: self.width,
            height: self.height,
            pitch: self.pitch.max(self.width),
            depth,
            layers,
            levels: self.levels.min(held),
            padded: self.padded,
        })
    }

    /// The first layer the texture shows and how many, out of its surface's.
    pub fn shown_layers(&self, surface: &Surface) -> Result<(u32, u32), Error> {
        let last = match self.kind {
            IMAGE_1D | IMAGE_2D | IMAGE_3D => self.base_layer,
            _ => self.last_layer.min(surface.layers - 1),
        };
        if self.base_layer > last || last >= surface.layers {
            return Err(Error::Request(format!(
                "the texture at {:#x} shows layers {} to {last} of {}",
                self.address, self.base_layer, surface.layers
            )));
        }
        Ok((self.base_layer, last - self.base_layer + 1))
    }
}
