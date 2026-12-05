//! The inverse of `read_level`: a level's elements, slice after slice as tight rows, put back
//! into the surface's bytes where the tile mode places each.

use super::layout::{Level, Surface};
use crate::model::Error;

impl Surface {
    /// Puts `texels` (as `read_level` gives them) into `bytes` at the level's elements;
    /// nothing else in `bytes` changes.
    pub fn write_level(
        &self,
        bytes: &mut [u8],
        level: &Level,
        swizzle: u32,
        texels: &[u8],
    ) -> Result<(), Error> {
        let size = self.element_bytes as usize;
        let elements = level.columns as usize * level.rows as usize * level.slices as usize;
        if texels.len() != elements * size {
            return Err(Error::Request(format!(
                "{} bytes for a level of {elements} elements of {size} bytes",
                texels.len()
            )));
        }
        let mut from = texels.chunks_exact(size);
        for slice in 0..level.slices {
            for y in 0..level.rows {
                for x in 0..level.columns {
                    let offset = self.element_offset(level, [x, y, slice], swizzle);
                    let place = usize::try_from(level.offset.saturating_add(offset));
                    let end = place.ok().and_then(|it| it.checked_add(size));
                    let element = place
                        .ok()
                        .zip(end)
                        .and_then(|(it, end)| bytes.get_mut(it..end));
                    let (Some(element), Some(texel)) = (element, from.next()) else {
                        return Err(Error::Request(format!(
                            "a surface's element is past its end: {offset:#x}"
                        )));
                    };
                    element.copy_from_slice(texel);
                }
            }
        }
        Ok(())
    }
}
