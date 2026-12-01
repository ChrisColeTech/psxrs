//! What an image says about itself: the size of a mip level and the number of levels.

use rspirv::spirv::{Capability, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ValueId};

/// Component 3 of `image_get_resinfo` is the number of mip levels.
const LEVELS: u8 = 3;

impl Emitter<'_> {
    pub(super) fn image_info(
        &mut self,
        image: ValueId,
        lod: ValueId,
        component: u8,
    ) -> Result<Word, Error> {
        let (image, _, shape) = self.loaded_image(image)?;
        self.builder.capability(Capability::ImageQuery);
        let word = self.types.word;
        if component == LEVELS {
            return self
                .builder
                .image_query_levels(word, None, image)
                .map_err(backend_error);
        }
        // A size has one number per coordinate: a layer count or a depth comes third.
        let sizes = shape.coordinates();
        if usize::from(component) >= sizes {
            return Err(Error::Spirv(format!(
                "size {component} of an image with {sizes} sizes is not emitted"
            )));
        }
        let vector = self.builder.type_vector(word, sizes as u32);
        let lod = self.id(lod)?;
        let size = self
            .builder
            .image_query_size_lod(vector, None, image, lod)
            .map_err(backend_error)?;
        self.builder
            .composite_extract(word, None, size, [u32::from(component)])
            .map_err(backend_error)
    }
}
