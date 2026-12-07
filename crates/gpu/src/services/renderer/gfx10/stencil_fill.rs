//! A dispatch that fills a depth target's stencil plane (GTA VI's program `94382e5b`: each
//! thread stores four user words at its own index through a V# over the plane; 4096 groups, a
//! stencil clear done by compute). The device's image doesn't take what a dispatch stores in
//! memory, so once it ran the plane's memory is read: when it is one byte over the whole plane,
//! the device's stencil becomes that byte in every level and the depth stays, and the plane's
//! memory counts as the device's (`Rendered::stencil_synced`). A store over only part of the
//! plane, or one that leaves more than one byte, is refused by name.

use os::GuestAccess;

use super::refuse;
use crate::model::Error;
use crate::model::gfx10::surfaces::Target;
use crate::services::renderer::DeviceRenderer;

/// The one byte the plane `(address, bytes)` of the depth surface at `surface` holds after a
/// store through `stored`, which covers all of it.
fn one_byte(
    surface: u64,
    plane: (u64, u64),
    stored: (u64, u64),
    guest: &dyn GuestAccess,
) -> Result<u8, Error> {
    let ((at, bytes), (plane, size)) = (stored, plane);
    if at > plane || at.saturating_add(bytes) < plane + size {
        return refuse(format!(
            "a dispatch stored into {bytes:#x} bytes at {at:#x}, not the whole stencil plane \
             ({size:#x} bytes at {plane:#x}) of the depth surface at {surface:#x}"
        ));
    }
    let mut held = vec![0; size as usize];
    guest.read(plane, &mut held)?;
    let value = held.first().copied().unwrap_or(0);
    match held.iter().position(|byte| *byte != value) {
        None => Ok(value),
        Some(index) => refuse(format!(
            "a dispatch left the stencil plane at {plane:#x} of the depth surface at \
             {surface:#x} holding {value:#x} and, at {:#x}, {:#x}",
            plane + index as u64,
            held[index]
        )),
    }
}

impl DeviceRenderer {
    /// The stencil plane of `target` was stored to through the memory `stored`.
    pub fn stencil_filled(
        &mut self,
        target: &Target,
        stored: (u64, u64),
        guest: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let address = target.address;
        let Some(plane) = target.stencil_plane() else {
            return refuse(format!(
                "the depth surface at {address:#x} has no stencil plane"
            ));
        };
        let value = one_byte(address, plane, stored, guest)?;
        match self
            .recorder
            .device()?
            .fill_stencil(address, u32::from(value))?
        {
            true => {
                self.rendered.stencil_synced(address);
                Ok(())
            }
            false => Err(Error::Driver(format!(
                "the device has no depth target with a stencil plane at {address:#x}"
            ))),
        }
    }
}

#[cfg(test)]
#[path = "tests/stencil_fill.rs"]
mod tests;
