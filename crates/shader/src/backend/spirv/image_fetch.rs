//! A dispatch's texel fetch, which answers 0 for a texel outside the mip as the console does
//! (`image_stores.rs`), and the read of a texel of an image the program also stores to.

use rspirv::dr::Operand;
use rspirv::spirv::{Capability, ImageOperands, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ValueId};

impl Emitter<'_> {
    /// A fetch that gives 0 for a texel outside the mip: it reads texel 0 then, which every
    /// image has. Only dispatches take it so far: graphics programs keep the plain fetch
    /// until their own runs check it.
    /// `component` is the texels' type: integer texels' words are given as the float vector
    /// every texel value is.
    pub(super) fn fetch_inside(
        &mut self,
        (image, component): (Word, Word),
        coordinates: &[ValueId],
        lod: Word,
    ) -> Result<Word, Error> {
        self.builder.capability(Capability::ImageQuery);
        let count = coordinates.len();
        let vector = self.vector_of(self.types.word, count);
        let size =
            (self.builder.image_query_size_lod(vector, None, image, lod)).map_err(backend_error)?;
        let (at, inside) = self.inside(coordinates, size)?;
        let at = self.inside_or_origin(at, inside, count)?;
        let operands = [Operand::IdRef(lod)];
        let texel = self.builder.type_vector(component, 4);
        let fetched =
            self.builder
                .image_fetch(texel, None, image, at, Some(ImageOperands::LOD), operands);
        let fetched = self.as_floats(fetched.map_err(backend_error)?, texel)?;
        self.zero_outside(fetched, inside)
    }

    /// A texel read as `texel` (a vector of floats or of integers), as floats.
    fn as_floats(&mut self, read: Word, texel: Word) -> Result<Word, Error> {
        let vec4 = self.types.vec4;
        match texel == vec4 {
            true => Ok(read),
            false => (self.builder.bitcast(vec4, None, read)).map_err(backend_error),
        }
    }

    /// `at` when `inside`, texel 0 when not.
    fn inside_or_origin(&mut self, at: Word, inside: Word, count: usize) -> Result<Word, Error> {
        let word = self.types.word;
        let zero = self.builder.constant_bit32(word, 0);
        let origin = self.splat_constant(zero, word, count);
        let vector = self.vector_of(word, count);
        let each = self.each(inside, count)?;
        (self.builder.select(vector, None, each, at, origin)).map_err(backend_error)
    }

    /// The texel read when `inside`, four zeros when not.
    fn zero_outside(&mut self, texel: Word, inside: Word) -> Result<Word, Error> {
        let vec4 = self.types.vec4;
        let float_zero = self.builder.constant_bit32(self.types.float, 0);
        let nothing = self.builder.constant_composite(vec4, vec![float_zero; 4]);
        let each = self.each(inside, 4)?;
        (self.builder.select(vec4, None, each, texel, nothing)).map_err(backend_error)
    }

    /// A texel of a storage image (`OpImageRead`, the view's format: Vulkan's
    /// `shaderStorageImageReadWithoutFormat`), 0 outside the image. A storage view has one
    /// level, so a load that names one is refused.
    pub(super) fn read_stored(
        &mut self,
        image: ValueId,
        coordinates: &[ValueId],
        lod: Option<ValueId>,
    ) -> Result<Word, Error> {
        if lod.is_some() {
            let text = format!(
                "image {} is stored to and read at a mip level: no rule",
                image.0
            );
            return Err(Error::Spirv(text));
        }
        let (loaded, ..) = self.loaded_image(image)?;
        self.builder.capability(Capability::ImageQuery);
        self.builder
            .capability(Capability::StorageImageReadWithoutFormat);
        let count = coordinates.len();
        let vector = self.vector_of(self.types.word, count);
        let size = (self.builder.image_query_size(vector, None, loaded)).map_err(backend_error)?;
        let (at, inside) = self.inside(coordinates, size)?;
        let at = self.inside_or_origin(at, inside, count)?;
        let component = self.texel_component(image);
        let texel = self.builder.type_vector(component, 4);
        let read =
            (self.builder.image_read(texel, None, loaded, at, None, [])).map_err(backend_error)?;
        let read = self.as_floats(read, texel)?;
        self.zero_outside(read, inside)
    }
}
