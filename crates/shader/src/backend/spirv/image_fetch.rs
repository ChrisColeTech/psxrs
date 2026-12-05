//! A dispatch's texel fetch, which answers 0 for a texel outside the mip as the console does
//! (`image_stores.rs`).

use rspirv::dr::Operand;
use rspirv::spirv::{Capability, ImageOperands, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ValueId};

impl Emitter<'_> {
    /// A fetch that gives 0 for a texel outside the mip: it reads texel 0 then, which every
    /// image has. Only dispatches take it so far: graphics programs keep the plain fetch
    /// until their own runs check it.
    pub(super) fn fetch_inside(
        &mut self,
        image: Word,
        coordinates: &[ValueId],
        lod: Word,
    ) -> Result<Word, Error> {
        self.builder.capability(Capability::ImageQuery);
        let count = coordinates.len() as u32;
        let vector = self.builder.type_vector(self.types.word, count);
        let size =
            (self.builder.image_query_size_lod(vector, None, image, lod)).map_err(backend_error)?;
        let (at, inside) = self.inside(coordinates, size)?;
        let zero = self.builder.constant_bit32(self.types.word, 0);
        let origin = self
            .builder
            .constant_composite(vector, vec![zero; count as usize]);
        let each = self.each(inside, count)?;
        let at = (self.builder.select(vector, None, each, at, origin)).map_err(backend_error)?;
        let operands = [Operand::IdRef(lod)];
        let vec4 = self.types.vec4;
        let fetched =
            self.builder
                .image_fetch(vec4, None, image, at, Some(ImageOperands::LOD), operands);
        let fetched = fetched.map_err(backend_error)?;
        let float_zero = self.builder.constant_bit32(self.types.float, 0);
        let nothing = self.builder.constant_composite(vec4, vec![float_zero; 4]);
        let each = self.each(inside, 4)?;
        (self.builder.select(vec4, None, each, fetched, nothing)).map_err(backend_error)
    }

    /// `condition` in each of `count` components: a select of vectors takes a vector of
    /// conditions before SPIR-V 1.4.
    fn each(&mut self, condition: Word, count: u32) -> Result<Word, Error> {
        let boolean = self.builder.type_bool();
        let vector = self.builder.type_vector(boolean, count);
        let components = vec![condition; count as usize];
        (self.builder.composite_construct(vector, None, components)).map_err(backend_error)
    }
}
