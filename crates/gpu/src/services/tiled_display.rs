//! A tiled display buffer that is flipped although nothing was rendered into it: what the
//! console shows is the buffer's memory, detiled.
//! reference-matched: shadPS4Plus `video_core/texture_cache/image_info.cpp:38-55` (a tiled
//! display buffer is in the 2D display mode, its pitch a multiple of 128).

use os::{GuestAccess, RegistryError, Surface};

use crate::constants::HOST;
use crate::constants::tiling::DISPLAY_2D;
use crate::model::tiling::{self, TileMode};
use crate::model::{Error, SurfaceShape};

/// The buffer as the detiler knows it.
fn surface(shape: &SurfaceShape) -> Result<tiling::Surface, Error> {
    shape.byte_count()?;
    Ok(tiling::Surface {
        mode: TileMode::from_index(DISPLAY_2D)?,
        element_bytes: shape.format.texel_bytes() as u32,
        block: 1,
        width: shape.width,
        height: shape.height,
        pitch: shape.pitch,
        depth: 1,
        layers: 1,
        levels: 1,
        padded: false,
    })
}

/// The picture in the buffer's memory: tight rows of its own texels.
pub fn read(
    buffer: &Surface,
    shape: &SurfaceShape,
    memory: &dyn GuestAccess,
) -> Result<Vec<u8>, RegistryError> {
    let refuse = |error: Error| RegistryError::new(HOST, "present", error.to_string());
    let surface = surface(shape).map_err(refuse)?;
    let layout = surface.layout().map_err(refuse)?;
    let (address, swizzle) = surface.split_swizzle(buffer.address).map_err(refuse)?;
    if swizzle != 0 {
        return Err(refuse(Error::Unsupported(format!(
            "a tiled display buffer at {:#x}, inside a macro tile",
            buffer.address
        ))));
    }
    let mut bytes = vec![0u8; layout.bytes as usize];
    memory.read(address, &mut bytes)?;
    let mut rows = Vec::new();
    for level in &layout.levels {
        rows = surface.read_level(&bytes, level, 0).map_err(refuse)?;
    }
    Ok(rows)
}
