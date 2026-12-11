//! Storage images: `image_store`, and texel fetches that answer as the console's do for a
//! texel outside the image.
//!
//! **Out of range.** The console drops a store to a texel outside the image and answers 0 for a
//! load from one (gfx10 address checking; GTA VI's first dispatch stores 40 x 40 threads into
//! a 33 x 33 volume and loads texel 1 of a 1 x 1 image). Vulkan leaves both undefined unless
//! the device's robust image access is on, so the module checks each coordinate against the
//! image's size: a store outside is skipped, and a fetch outside reads texel 0 and gives 0.
//!
//! **Numbers.** An image whose T# has an integer number format is a storage image of integer
//! texels (`texel_number`), whose view has that format: a store writes the data registers'
//! words as they are, and a read gives the texel's words.
//!
//! **Levels.** A storage view has one mip level. A store that names one (`image_store_mip`)
//! is emitted to the bound view: the dispatch's check shows that every access through the
//! binding names the same level, one number for the dispatch (`dispatch_levels.rs`), and the
//! device binds a view of that level (`DispatchModule::image_levels`).

use rspirv::spirv::{Capability, SelectionControl, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, Operation, TexelNumber, ValueId};

#[path = "image_degamma.rs"]
mod degamma;
#[path = "image_order.rs"]
mod order;

impl Emitter<'_> {
    /// Whether the program stores to the image: it is then declared a storage image.
    pub(super) fn stored(&self, image: ValueId) -> bool {
        let stores = |operation: &Operation| matches!(operation, Operation::StoreTexel { image: stored, .. } if *stored == image);
        self.program.block.iter().any(stores)
    }

    /// The coordinates as words (a vector, or one word), and whether every one is below the
    /// image's size (`size` is the image's own size, of the same length).
    pub(super) fn inside(
        &mut self,
        coordinates: &[ValueId],
        size: Word,
    ) -> Result<(Word, Word), Error> {
        let at = self.word_vector(coordinates)?;
        let boolean = self.builder.type_bool();
        if coordinates.len() == 1 {
            let below = self.builder.u_less_than(boolean, None, at, size);
            return Ok((at, below.map_err(backend_error)?));
        }
        let booleans = self.vector_of(boolean, coordinates.len());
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
        let Some(shape) = self.program.value(image)?.kind.image_shape() else {
            return Err(Error::Spirv(format!("value {} is not an image", image.0)));
        };
        let image_type = self.storage_image_type(image, shape);
        let variable = self.id(image)?;
        let loaded =
            (self.builder.load(image_type, None, variable, None, [])).map_err(backend_error)?;
        self.builder.capability(Capability::ImageQuery);
        let vector = self.vector_of(self.types.word, coordinates.len());
        let size = (self.builder.image_query_size(vector, None, loaded)).map_err(backend_error)?;
        let (at, mut condition) = self.inside(coordinates, size)?;
        if let Some(guard) = guard {
            let boolean = self.builder.type_bool();
            let lane = self.id(guard)?;
            condition = (self.builder.logical_and(boolean, None, condition, lane))
                .map_err(backend_error)?;
        }
        let component = self.texel_component(image);
        let mut channels = Vec::with_capacity(values.len());
        for value in values {
            let channel = match self.texel_number(image) {
                TexelNumber::Float => self.float(value)?,
                TexelNumber::Unsigned => self.id(value)?,
                TexelNumber::Signed => {
                    let word = self.id(value)?;
                    (self.builder.bitcast(component, None, word)).map_err(backend_error)?
                }
            };
            channels.push(channel);
        }
        let channels = self.in_store_order(image, channels);
        let vector = self.builder.type_vector(component, 4);
        let texel =
            (self.builder.composite_construct(vector, None, channels)).map_err(backend_error)?;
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
