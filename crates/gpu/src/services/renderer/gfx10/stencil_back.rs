//! A depth target's stencil plane used as memory (a dispatch reads it through a buffer): the
//! device's stencil texels are read back and laid out as the plane's swizzle mode places them
//! (`Layout::chain`, a byte a texel, every level), so the memory holds what was drawn. The
//! target stays, and `Rendered` says the plane's memory holds what was drawn until the next
//! draw into the target (`model/gfx10/surfaces/stencil.rs`). The depth plane isn't put in
//! memory: a use of that is refused, as is one of the HTILE.

use os::GuestAccess;

use super::super::DeviceRenderer;
use crate::model::Error;
use crate::model::gfx10::surfaces::Target;

impl DeviceRenderer {
    /// The depth target whose stencil plane the memory is in (`stores_into_stencil`).
    pub(crate) fn stencil_target(&self, address: u64, bytes: u64) -> Option<Target> {
        self.rendered.stencil_plane_in(address, bytes)
    }

    /// Puts the target's stencil texels in the plane's memory. It counts as in memory even when
    /// that fails, so no caller tries again forever; the failure stops the use.
    pub(super) fn stencil_back(
        &mut self,
        target: &Target,
        guest: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let (at, plane) = (target.address, target.layout.stencil);
        self.rendered.stencil_synced(at);
        let surface = target.layout.chain(1)?;
        let layout = surface.layout()?;
        let taken = self.recorder.device()?.read_stencil(at)?;
        let texels = taken
            .ok_or_else(|| Error::Driver(format!("the device keeps no stencil at {at:#x}")))?;
        let size = usize::try_from(layout.bytes)
            .map_err(|_| Error::Request(format!("the stencil of {at:#x}: its size")))?;
        let mut raw = vec![0; size];
        guest.read(plane, &mut raw)?;
        // The device's levels follow each other, level 0 first, as tight rows.
        let mut start = 0;
        for (index, level) in layout.levels.iter().enumerate() {
            let elements = level.columns as usize * level.rows as usize * level.slices as usize;
            let part = texels.get(start..start + elements).ok_or_else(|| {
                Error::Driver(format!(
                    "the stencil of {at:#x}: level {index} read back short"
                ))
            })?;
            surface.write_level(&mut raw, level, 0, part)?;
            start += elements;
        }
        guest.write(plane, &raw)?;
        Ok(())
    }
}
