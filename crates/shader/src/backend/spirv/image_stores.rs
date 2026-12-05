//! Storage images: `image_store`, and texel fetches that answer as the console's do for a
//! texel outside the image.
//!
//! **Out of range.** The console drops a store to a texel outside the image and answers 0 for a
//! load from one (gfx10 address checking; GTA VI's first dispatch stores 40 x 40 threads into
//! a 33 x 33 volume and loads texel 1 of a 1 x 1 image). Vulkan leaves both undefined unless
//! the device's robust image access is on, so the module checks each coordinate against the
//! image's size: a store outside is skipped, and a fetch outside reads texel 0 and gives 0.

use rspirv::spirv::{Capability, Dim, ImageFormat, SelectionControl, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ImageShape, Operation, ValueId, ValueKind};

impl Emitter<'_> {
    /// Whether the program stores to the image: it is then declared a storage image.
    pub(super) fn stored(&self, image: ValueId) -> bool {
        let stores = |operation: &Operation| matches!(operation, Operation::StoreTexel { image: stored, .. } if *stored == image);
        self.program.block.iter().any(stores)
    }

    /// A storage image of float texels, its format taken from the bound view (Vulkan's
    /// `shaderStorageImageWriteWithoutFormat`).
    pub(super) fn storage_image_type(&mut self, shape: ImageShape) -> Word {
        let (dim, arrayed) = match shape {
            ImageShape::Plane => (Dim::Dim2D, 0),
            ImageShape::Layers => (Dim::Dim2D, 1),
            ImageShape::Volume => (Dim::Dim3D, 0),
        };
        self.builder
            .capability(Capability::StorageImageWriteWithoutFormat);
        let float = self.types.float;
        self.builder
            .type_image(float, dim, 0, arrayed, 0, 2, ImageFormat::Unknown, None)
    }

    /// The coordinates as one vector of words, and whether every one is below the image's
    /// size (`size` is the image's own size vector, of the same length).
    pub(super) fn inside(
        &mut self,
        coordinates: &[ValueId],
        size: Word,
    ) -> Result<(Word, Word), Error> {
        let mut words = Vec::with_capacity(coordinates.len());
        for coordinate in coordinates {
            words.push(self.id(*coordinate)?);
        }
        let count = words.len() as u32;
        let vector = self.builder.type_vector(self.types.word, count);
        let at = self
            .builder
            .composite_construct(vector, None, words)
            .map_err(backend_error)?;
        let boolean = self.builder.type_bool();
        let booleans = self.builder.type_vector(boolean, count);
        let below = self
            .builder
            .u_less_than(booleans, None, at, size)
            .map_err(backend_error)?;
        let all = self
            .builder
            .all(boolean, None, below)
            .map_err(backend_error)?;
        Ok((at, all))
    }

    pub(super) fn store_texel(
        &mut self,
        image: ValueId,
        coordinates: &[ValueId],
        values: [ValueId; 4],
        guard: Option<ValueId>,
    ) -> Result<(), Error> {
        let ValueKind::Image { shape, .. } = self.program.value(image)?.kind else {
            return Err(Error::Spirv(format!("value {} is not an image", image.0)));
        };
        let image_type = self.storage_image_type(shape);
        let variable = self.id(image)?;
        let loaded =
            (self.builder.load(image_type, None, variable, None, [])).map_err(backend_error)?;
        self.builder.capability(Capability::ImageQuery);
        let vector = (self.builder).type_vector(self.types.word, coordinates.len() as u32);
        let size = (self.builder.image_query_size(vector, None, loaded)).map_err(backend_error)?;
        let (at, mut condition) = self.inside(coordinates, size)?;
        if let Some(guard) = guard {
            let boolean = self.builder.type_bool();
            let lane = self.id(guard)?;
            condition = (self.builder.logical_and(boolean, None, condition, lane))
                .map_err(backend_error)?;
        }
        let mut channels = Vec::with_capacity(values.len());
        for value in values {
            channels.push(self.float(value)?);
        }
        let texel = (self
            .builder
            .composite_construct(self.types.vec4, None, channels))
        .map_err(backend_error)?;
        let (then, merge) = (self.builder.id(), self.builder.id());
        let builder = &mut self.builder;
        builder
            .selection_merge(merge, SelectionControl::NONE)
            .map_err(backend_error)?;
        (builder.branch_conditional(condition, then, merge, [])).map_err(backend_error)?;
        builder.begin_block(Some(then)).map_err(backend_error)?;
        (builder.image_write(loaded, at, texel, None, [])).map_err(backend_error)?;
        builder.branch(merge).map_err(backend_error)?;
        builder.begin_block(Some(merge)).map_err(backend_error)?;
        Ok(())
    }
}
