//! A stored image's texels back to guest memory (`compute_wave_images.rs`, and a draw's own
//! store in `renderer/execution.rs`): after a dispatch or draw, the memory holds what the
//! console's would (as `gfx10/stored_back.rs` reads one back), and the device lets the image go.

use os::GuestAccess;

use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::RenderDevice;

pub(super) fn write_back(
    device: &mut RenderDevice,
    texture: &Texture,
    guest: &dyn GuestAccess,
) -> Result<(), Error> {
    let at = texture.address;
    let surface = texture.surface()?;
    let taken = device.take_stored(at, u64::from(surface.element_bytes))?;
    let levels = taken.ok_or_else(|| Error::Driver(format!("no stored image at {at:#x}")))?;
    write_levels(guest, texture, &levels)
}

/// Writes each level's texels into the texture's surface in guest memory, as the surface's
/// layout places them; bytes the surface's levels don't cover keep what memory held.
pub(crate) fn write_levels(
    guest: &dyn GuestAccess,
    texture: &Texture,
    levels: &[Vec<u8>],
) -> Result<(), Error> {
    let at = texture.address;
    let surface = texture.surface()?;
    let layout = surface.layout()?;
    let mut raw = vec![0; usize::try_from(layout.bytes).unwrap_or(usize::MAX)];
    guest.read(at, &mut raw)?;
    for (level, texels) in layout.levels.iter().zip(levels) {
        surface.write_level(&mut raw, level, 0, texels)?;
    }
    crate::services::write_watch::note("a stored image's write-back", at, raw.len());
    guest.write(at, &raw)?;
    Ok(())
}
