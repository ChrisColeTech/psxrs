//! Guest memory that a drawn colour target covers, used again by the queue or a dispatch (a
//! load that reuses the memory for other data, a copy out of it). On the console the draws
//! wrote their texels there, so the memory is made to hold them first: the device's texels
//! are read back and laid out as the target's swizzle mode places them (linear rows, or 64
//! KiB render blocks, every level of a chain where the chain puts it), the DCC keys of each
//! level drawn, if it has them, say every block is uncompressed, and the device and `Rendered`
//! let the target go. Levels nothing drew into keep what memory holds. Then the use goes on as
//! for any memory.

use os::GuestAccess;

use super::super::DeviceRenderer;
use crate::model::Error;
use crate::model::gfx10::surfaces::{Layout, Target, UNCOMPRESSED_KEY};

impl DeviceRenderer {
    /// Puts the target's texels in its memory. It is forgotten even when that fails, so no
    /// caller tries again forever.
    pub(super) fn target_back(
        &mut self,
        target: &Target,
        guest: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let at = target.address;
        // One line for the log: a read-back is rare, and what follows depends on it.
        eprintln!(
            "the target at {at:#x} is put in memory: {:?}",
            target.layout
        );
        let drawn = self.rendered.drawn_levels(at);
        self.rendered.forget(at);
        let surface = target.surface()?;
        let layout = surface.layout()?;
        let taken = self.recorder.device()?.take_target(at)?;
        let texels =
            taken.ok_or_else(|| Error::Driver(format!("the device keeps no target at {at:#x}")))?;
        let size = usize::try_from(layout.bytes)
            .map_err(|_| Error::Request(format!("the target at {at:#x}: its size")))?;
        let mut raw = vec![0; size];
        guest.read(at, &mut raw)?;
        // The device's levels follow each other, level 0 first, as tight rows.
        let mut start = 0;
        for (index, level) in (0..).zip(&layout.levels) {
            let elements = level.columns as usize * level.rows as usize * level.slices as usize;
            let end = start + elements * surface.element_bytes as usize;
            let part = texels.get(start..end).ok_or_else(|| {
                Error::Driver(format!(
                    "the target at {at:#x}: level {index} read back short"
                ))
            })?;
            if drawn.contains(&index) {
                surface.write_level(&mut raw, level, 0, part)?;
            }
            start = end;
        }
        guest.write(at, &raw)?;
        for level in drawn {
            let layout = Layout {
                level,
                ..target.layout
            };
            let Some((keys, bytes)) = (Target { layout, ..*target }).keys() else {
                continue;
            };
            let size = usize::try_from(bytes)
                .map_err(|_| Error::Request(format!("the keys at {keys:#x}: their size")))?;
            guest.write(keys, &vec![UNCOMPRESSED_KEY; size])?;
        }
        Ok(())
    }
}
