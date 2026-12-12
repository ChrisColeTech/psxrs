//! A tiled level's elements read out as tight rows, element by element (`element_offset`),
//! on several threads for a large level (docs/waves/FLWIN-STALL.md item 3): First Light's
//! cutscene shots and level load bring 117 to 268 MB of new textures in one frame, and one
//! thread detiled about 730 MB/s (a 134 MB texture in 184 ms), so a frame waited for it. The
//! rows are cut into one band a thread; each band is the same bytes in the same place as one
//! thread made them.

use super::{Level, Surface};
use crate::model::Error;

/// A level smaller than this is read on the calling thread.
const BAND_LEAST: usize = 4 << 20;
/// The most threads one level is read on.
const BANDS_MOST: usize = 8;

impl Surface {
    /// The level's elements (`read_level`'s macro- and micro-tiled case).
    pub(super) fn read_elements(
        &self,
        bytes: &[u8],
        level: &Level,
        swizzle: u32,
    ) -> Result<Vec<u8>, Error> {
        let size = self.element_bytes as usize;
        let row = level.columns as usize * size;
        let rows = level.rows as usize * level.slices as usize;
        let mut out = vec![0; row * rows];
        if row == 0 || rows == 0 {
            return Ok(out);
        }
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let bands = (out.len() / BAND_LEAST).clamp(1, BANDS_MOST.min(cores));
        let band_rows = rows.div_ceil(bands);
        let fill = |first: usize, part: &mut [u8]| self.band(bytes, level, swizzle, first, part);
        if bands == 1 {
            fill(0, &mut out)?;
            return Ok(out);
        }
        std::thread::scope(|scope| {
            let parts = out.chunks_mut(band_rows * row).enumerate();
            let running: Vec<_> = parts
                .map(|(index, part)| scope.spawn(move || fill(index * band_rows, part)))
                .collect();
            for band in running {
                band.join().map_err(|_| {
                    Error::Request("a band of a texture's detiling stopped".into())
                })??;
            }
            Ok::<(), Error>(())
        })?;
        Ok(out)
    }

    /// Rows `first..` of the level (counted over its slices) into `part`, whole rows.
    fn band(
        &self,
        bytes: &[u8],
        level: &Level,
        swizzle: u32,
        first: usize,
        part: &mut [u8],
    ) -> Result<(), Error> {
        let size = self.element_bytes as usize;
        let row = level.columns as usize * size;
        let height = level.rows as usize;
        for (index, line) in part.chunks_mut(row).enumerate() {
            let at = first + index;
            let (slice, y) = ((at / height) as u32, (at % height) as u32);
            for (x, element) in (0..level.columns).zip(line.chunks_mut(size)) {
                let place = level.offset + self.element_offset(level, [x, y, slice], swizzle);
                let place = usize::try_from(place).unwrap_or(usize::MAX);
                let found = place
                    .checked_add(size)
                    .and_then(|end| bytes.get(place..end));
                let found = found.ok_or_else(|| {
                    Error::Request(format!("a surface's element is past its end: {place:#x}"))
                })?;
                element.copy_from_slice(found);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/elements.rs"]
mod tests;
