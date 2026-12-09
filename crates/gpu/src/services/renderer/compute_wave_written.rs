//! A stored image's texels back to guest memory (`compute_wave_images.rs`): after a wave-model
//! dispatch, the memory holds what the console's would (as `gfx10/stored_back.rs` reads one
//! back), and the device lets the image go.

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
    let layout = surface.layout()?;
    let taken = device.take_stored(at, u64::from(surface.element_bytes))?;
    let levels = taken.ok_or_else(|| Error::Driver(format!("no stored image at {at:#x}")))?;
    let mut raw = vec![0; usize::try_from(layout.bytes).unwrap_or(usize::MAX)];
    guest.read(at, &mut raw)?;
    for (level, texels) in layout.levels.iter().zip(&levels) {
        surface.write_level(&mut raw, level, 0, texels)?;
    }
    guest.write(at, &raw)?;
    Ok(())
}
