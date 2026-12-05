//! What an image says about itself: the size of a mip level and the number of levels.

use rspirv::spirv::{Capability, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ValueId, ValueKind};

/// Component 3 of `image_get_resinfo` is the number of mip levels.
const LEVELS: u8 = 3;

impl Emitter<'_> {
    /// A storage view has one level, its base: its size is that of level 0 only, and it has
    /// one level (as rps5e answers for a storage T#, `ps5gpu/src/shader/image.rs:1261-1276`).
    fn stored_info(&mut self, image: ValueId, lod: ValueId) -> Result<bool, Error> {
        if !self.stored(image) {
            return Ok(false);
        }
        if self.program.value(lod)?.kind != ValueKind::Constant(0) {
            let text = format!("the size of stored image {} at a computed level", image.0);
            return Err(Error::Spirv(format!("{text}: no rule")));
        }
        Ok(true)
    }

    pub(super) fn image_info(
        &mut self,
        image: ValueId,
        lod: ValueId,
        component: u8,
    ) -> Result<Word, Error> {
        let stored = self.stored_info(image, lod)?;
        let (loaded, _, shape) = self.loaded_image(image)?;
        self.builder.capability(Capability::ImageQuery);
        let word = self.types.word;
        if component == LEVELS && stored {
            return Ok(self.builder.constant_bit32(word, 1));
        }
        if component == LEVELS {
            return self
                .builder
                .image_query_levels(word, None, loaded)
                .map_err(backend_error);
        }
        // A size has one number per coordinate: a layer count or a depth comes last.
        let sizes = shape.coordinates();
        if usize::from(component) >= sizes {
            return Err(Error::Spirv(format!(
                "size {component} of an image with {sizes} sizes is not emitted"
            )));
        }
        let vector = self.vector_of(word, sizes);
        let size = match stored {
            true => self.builder.image_query_size(vector, None, loaded),
            false => {
                let lod = self.id(lod)?;
                self.builder.image_query_size_lod(vector, None, loaded, lod)
            }
        }
        .map_err(backend_error)?;
        if sizes == 1 {
            return Ok(size);
        }
        self.builder
            .composite_extract(word, None, size, [u32::from(component)])
            .map_err(backend_error)
    }
}
