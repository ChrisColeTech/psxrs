//! A dispatch that rewrites a drawn depth surface's HTILE (GTA VI's program `62f2c13c`: each
//! thread loads four HTILE words at its own index, puts a value in each word of a cleared tile,
//! and stores them back), the depth counterpart of `dcc_fill.rs`. The DB reads depth through
//! HTILE, so after it every tile whose word is a cleared one reads as that word's depth.
//!
//! **Its HTILE in memory must be the console's** for the dispatch to see what the console's
//! does: no draw of ours may have written the surface's depth (a depth write or a clear would
//! have changed HTILE on the console, and ours never write guest memory). Such a surface is
//! opened to the dispatch (`gfx10/dispatch/keys.rs`); any other stays refused by the memory
//! check. A surface that a draw of ours used keeps stencil out of HTILE: every other use of
//! one that isn't a clear is refused (`depth.rs`).
//!
//! After the dispatch the words are read: when all are one cleared word (`depth_start.rs`,
//! AnyPS5 `htileProvesClear`), the device's depth plane becomes that depth and its stencil
//! stays. Anything else is refused by name.

use os::GuestAccess;

use super::depth_start::{CLEARED_TO_ONE, CLEARED_TO_ZERO};
use super::htile::{self, Cleared};
use super::refuse;
use crate::model::Error;
use crate::model::gfx10::surfaces::{Format, Layout, Rendered, Target};
use crate::services::renderer::DeviceRenderer;

/// Notes that a draw wrote the depth of the surface at `address`.
pub(super) fn wrote(rendered: &mut Rendered, address: u64) {
    if !rendered.depth_written.contains(&address) {
        rendered.depth_written.push(address);
    }
}

/// The drawn depth surface whose HTILE holds all of these bytes, and whose depth no draw of
/// ours wrote.
pub(crate) fn htile_of(rendered: &Rendered, address: u64, bytes: u64) -> Option<Target> {
    let inside = |target: &&Target| {
        let depth = matches!(target.layout.format, Format::Depth(_));
        let unwritten = !rendered.depth_written.contains(&target.address);
        // Every level's HTILE.
        let (at, size) = (target.layout.htile, target.layout.htile_bytes());
        let within = at != 0 && address >= at && address.saturating_add(bytes) <= at + size;
        depth && unwritten && within
    };
    rendered.targets().iter().find(inside).copied()
}

/// Records `target`'s level as cleared in full at `point`, with the HTILE it holds now.
fn cleared_in_full(cleared: &mut Cleared, target: &Target, point: u64, guest: &dyn GuestAccess) {
    let held = htile::read(target, guest);
    cleared.add(target, point, held.clone(), held);
}

impl DeviceRenderer {
    /// The drawn depth surface whose HTILE a dispatch may rewrite (`htile_of`).
    pub fn htile_target(&self, address: u64, bytes: u64) -> Option<Target> {
        htile_of(&self.rendered, address, bytes)
    }

    /// The surface's HTILE in `rewritten` (an address and bytes) was rewritten: the device
    /// depth of each level whose HTILE is there becomes the words' cleared depth.
    ///
    /// A level whose words all prove a clear is also recorded as cleared in full, at `point`
    /// (the last point where the CPU could act), so a depth test on it that follows with no
    /// such point between, and the same HTILE, is answered by the device's depth
    /// (`htile.rs`): the dispatch cleared it as a rectangle draw of ours would have.
    pub fn htile_filled(
        &mut self,
        target: &Target,
        (at, bytes): (u64, u64),
        (guest, point): (&dyn GuestAccess, u64),
    ) -> Result<(), Error> {
        let levels = target.levels_in(at, bytes);
        for level in levels {
            self.level_rewritten(target, level, guest)?;
            let layout = Layout {
                level,
                ..target.layout
            };
            let level_target = Target { layout, ..*target };
            self.rendered.add(level_target);
            cleared_in_full(&mut self.cleared, &level_target, point, guest);
        }
        Ok(())
    }

    /// `htile_filled` for one level.
    fn level_rewritten(
        &mut self,
        target: &Target,
        level: u32,
        guest: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let at = target.address;
        let Some((address, bytes)) = target.level_metadata(level) else {
            return refuse(format!("HTILE of the surface at {at:#x}, which has none"));
        };
        let mut held = vec![0; bytes as usize];
        guest.read(address, &mut held)?;
        let words: Vec<u32> = held
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect();
        let first = words.first().copied().unwrap_or(u32::MAX);
        let one = words.iter().all(|word| *word == first);
        let depth = match first {
            CLEARED_TO_ZERO if one => 0.0,
            CLEARED_TO_ONE if one => 1.0,
            _ => {
                return refuse(format!(
                    "a dispatch rewrote the HTILE at {address:#x} of the depth surface at \
                     {at:#x} with {}",
                    match one {
                        true => format!("{first:#x} in every word, not a cleared tile"),
                        false => "more than one word".to_owned(),
                    }
                ));
            }
        };
        match self.recorder.device()?.fill_depth(at, depth, level)? {
            true => Ok(()),
            false => Err(Error::Driver(format!(
                "the device has no depth target at {at:#x}"
            ))),
        }
    }
}

#[cfg(test)]
#[path = "tests/htile_fill.rs"]
mod tests;
