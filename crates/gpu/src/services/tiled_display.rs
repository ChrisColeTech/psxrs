//! A tiled display buffer that is flipped although nothing was rendered into it: what the
//! console shows is the buffer's memory, detiled. There is no detiler for display memory yet,
//! so the one case that needs none is shown (every texel of the buffer the same: a title's
//! first flip of a buffer it has not drawn, Neptunia x SK's opaque-black first frame) and any
//! other is refused by name.

use os::{GuestAccess, RegistryError, Surface};

use crate::constants::HOST;
use crate::model::{SurfaceShape, single_texel};

/// Passes when the buffer's memory holds one texel value throughout, so that its first rows
/// read as they are stored are the picture; otherwise refuses and says why.
pub fn check(
    surface: &Surface,
    shape: &SurfaceShape,
    memory: &dyn GuestAccess,
) -> Result<(), RegistryError> {
    let refuse = |reason: String| RegistryError::new(HOST, "present", reason);
    let count = shape
        .tiled_byte_count()
        .map_err(|error| refuse(error.to_string()))?;
    let mut bytes = vec![0u8; count as usize];
    memory.read(surface.address, &mut bytes)?;
    match single_texel(&bytes) {
        Some(_) => Ok(()),
        None => Err(refuse(format!(
            "the display buffer at {:#x} is tiled, nothing was rendered into it and its memory \
             holds more than one texel value: detiling display memory is not implemented",
            surface.address
        ))),
    }
}
