//! A depth target's stencil plane read as memory (a dispatch reads it through a buffer, GTA VI's
//! `0xfbc3da0000`, the stencil plane of the 2048 x 2048 depth target `0xfbc2da0000`). The device
//! has the plane's texels and the memory doesn't, so they are put in memory first
//! (`renderer/gfx10/stencil_back.rs`); the target stays, and its plane's memory holds what was
//! drawn until the next draw into it. Its depth plane and its HTILE are not so: a use of those
//! is refused as ever.

use super::{Format, Rendered, Target};

/// Whether the memory `(address, bytes)` meets the range `(start, size)`.
fn meets((start, size): (u64, u64), (address, bytes): (u64, u64)) -> bool {
    let (end, other) = (start.saturating_add(size), address.saturating_add(bytes));
    size != 0 && bytes != 0 && start < other && address < end
}

impl Rendered {
    /// The depth target whose stencil plane the memory is in, when its memory isn't the
    /// device's yet.
    pub fn stencil_in(&self, address: u64, bytes: u64) -> Option<Target> {
        let found = self.targets.iter().find(|target| {
            matches!(target.layout.format, Format::Depth(_))
                && !self.stencil_synced.contains(&target.address)
                && meets(target.ranges()[1], (address, bytes))
        });
        found.copied()
    }

    /// The depth target whose stencil plane the memory is in, in memory or not.
    pub fn stencil_plane_in(&self, address: u64, bytes: u64) -> Option<Target> {
        let found = self.targets.iter().find(|target| {
            let plane = target.ranges()[1];
            matches!(target.layout.format, Format::Depth(_)) && meets(plane, (address, bytes))
        });
        found.copied()
    }

    /// The memory of the stencil plane of the target at `address` holds what was drawn.
    pub fn stencil_synced(&mut self, address: u64) {
        if !self.stencil_synced.contains(&address) {
            self.stencil_synced.push(address);
        }
    }

    /// Whether the memory is in the target's stencil plane alone, whose memory holds what was
    /// drawn: not in its depth plane or its HTILE.
    pub(super) fn stencil_holds(&self, target: &Target, memory: (u64, u64)) -> bool {
        let [depth, stencil, htile] = target.ranges();
        self.stencil_synced.contains(&target.address)
            && meets(stencil, memory)
            && !meets(depth, memory)
            && !meets(htile, memory)
    }
}
