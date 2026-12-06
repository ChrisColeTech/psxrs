//! The memory of one level of a target: its texels, its stencil plane and its compression data
//! (where each is: `levels.rs`).

use super::{Format, Target};

impl Target {
    /// Its address and its drawn level, which name the level of the surface.
    pub fn surface_level(&self) -> (u64, u32) {
        (self.address, self.layout.level)
    }

    /// The drawn level's stencil plane: the address and the bytes; `None` without one.
    pub fn stencil_plane(&self) -> Option<(u64, u64)> {
        let [_, plane, _] = self.ranges();
        (plane.1 != 0).then_some(plane)
    }

    /// The drawn level's texels in memory: the address and the bytes.
    pub fn level_texels(&self) -> (u64, u64) {
        self.ranges()[0]
    }

    /// The drawn level's HTILE: the address and the bytes. `None` without one, and for colour.
    pub fn htile(&self) -> Option<(u64, u64)> {
        let depth = matches!(self.layout.format, Format::Depth(_));
        self.level_metadata(self.layout.level).filter(|_| depth)
    }

    /// The compression data of `level` (HTILE or DCC keys): the address and the bytes. The
    /// levels in the mip tail share one block. `None` without any.
    pub fn level_metadata(&self, level: u32) -> Option<(u64, u64)> {
        let (offset, bytes) = self.layout.metadata(level);
        let htile = self.layout.htile;
        (htile != 0 && bytes != 0).then_some((htile + offset, bytes))
    }

    /// The levels whose compression data shares any byte with `bytes` at `address`.
    pub fn levels_in(&self, address: u64, bytes: u64) -> Vec<u32> {
        let meets = |(start, size): (u64, u64)| {
            start < address.saturating_add(bytes) && address < start.saturating_add(size)
        };
        let levels = 0..self.layout.levels;
        levels
            .filter(|level| self.level_metadata(*level).is_some_and(meets))
            .collect()
    }
}
