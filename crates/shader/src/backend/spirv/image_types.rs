//! How an image of each shape is declared, and the coordinate vectors that address it. A 1D
//! image takes one coordinate, which SPIR-V gives as a scalar, not a vector of one.

use rspirv::spirv::{Capability, Dim, ImageFormat, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ImageShape, TexelNumber, ValueId};

impl Emitter<'_> {
    /// The SPIR-V dimension of a shape and whether it is arrayed. 1D needs a capability:
    /// `Sampled1D` to read through a sampled image, `Image1D` for a storage image.
    fn dimension(&mut self, shape: ImageShape, storage: bool) -> (Dim, u32) {
        let (dim, arrayed) = match shape {
            ImageShape::Line => (Dim::Dim1D, 0),
            ImageShape::LineLayers => (Dim::Dim1D, 1),
            ImageShape::Plane => (Dim::Dim2D, 0),
            ImageShape::Layers => (Dim::Dim2D, 1),
            ImageShape::Volume => (Dim::Dim3D, 0),
        };
        if dim == Dim::Dim1D {
            let capability = match storage {
                true => Capability::Image1D,
                false => Capability::Sampled1D,
            };
            self.builder.capability(capability);
        }
        (dim, arrayed)
    }

    /// The type an image of this shape is declared and loaded as: sampled, float texels.
    pub(super) fn image_type(&mut self, shape: ImageShape) -> Word {
        let (dim, arrayed) = self.dimension(shape, false);
        let float = self.types.float;
        self.builder
            .type_image(float, dim, 0, arrayed, 0, 1, ImageFormat::Unknown, None)
    }

    /// The sampled-image type `image` is declared and loaded as: `image_type`'s, with the
    /// texels it holds (`texel_number`; a dispatch fetches integer texels, never filters them).
    pub(super) fn bound_image_type(&mut self, image: ValueId, shape: ImageShape) -> Word {
        let (dim, arrayed) = self.dimension(shape, false);
        let component = self.texel_component(image);
        self.builder
            .type_image(component, dim, 0, arrayed, 0, 1, ImageFormat::Unknown, None)
    }

    /// A storage image of the texels `image` holds (`texel_number`), its format taken from the
    /// bound view (Vulkan's `shaderStorageImageWriteWithoutFormat`, and `...ReadWithoutFormat`
    /// to read it).
    pub(super) fn storage_image_type(&mut self, image: ValueId, shape: ImageShape) -> Word {
        let (dim, arrayed) = self.dimension(shape, true);
        self.builder
            .capability(Capability::StorageImageWriteWithoutFormat);
        let component = self.texel_component(image);
        self.builder
            .type_image(component, dim, 0, arrayed, 0, 2, ImageFormat::Unknown, None)
    }

    /// What the stored image `image` holds: the dispatch's number for its binding, else floats.
    pub(super) fn texel_number(&self, image: ValueId) -> TexelNumber {
        let plan = &self.analysis.discovery.resources;
        let images = plan.images.iter().map(|it| (it.value, it.binding));
        let mut bindings = images.chain(plan.built_images.iter().map(|it| (it.value, it.binding)));
        let Some((_, binding)) = bindings.find(|(value, _)| *value == image) else {
            return TexelNumber::Float;
        };
        let numbers = &self.binary.registers.texel_numbers;
        let found = numbers.iter().find(|(at, _)| *at == binding);
        found.map_or(TexelNumber::Float, |(_, number)| *number)
    }

    /// The component type of `image`'s texels.
    pub(super) fn texel_component(&self, image: ValueId) -> Word {
        match self.texel_number(image) {
            TexelNumber::Float => self.types.float,
            TexelNumber::Unsigned => self.types.word,
            TexelNumber::Signed => self.types.int,
        }
    }

    /// A vector of `count` of `component`, or `component` itself for one.
    pub(super) fn vector_of(&mut self, component: Word, count: usize) -> Word {
        match count {
            1 => component,
            count => self.builder.type_vector(component, count as u32),
        }
    }

    /// `parts` as one vector of `component`s, or the part itself when there is one.
    pub(super) fn gather_parts(
        &mut self,
        component: Word,
        parts: Vec<Word>,
    ) -> Result<Word, Error> {
        if let [part] = parts.as_slice() {
            return Ok(*part);
        }
        let vector = self.vector_of(component, parts.len());
        (self.builder.composite_construct(vector, None, parts)).map_err(backend_error)
    }

    /// The values as floats in one vector (or one float).
    pub(super) fn float_vector(&mut self, values: &[ValueId]) -> Result<Word, Error> {
        let mut floats = Vec::with_capacity(values.len());
        for value in values {
            floats.push(self.float(*value)?);
        }
        self.gather_parts(self.types.float, floats)
    }

    /// The values as words in one vector (or one word).
    pub(super) fn word_vector(&mut self, values: &[ValueId]) -> Result<Word, Error> {
        let mut words = Vec::with_capacity(values.len());
        for value in values {
            words.push(self.id(*value)?);
        }
        self.gather_parts(self.types.word, words)
    }

    /// A constant of signed texel counts, one per coordinate that can be offset.
    pub(super) fn texel_offset(&mut self, offset: [i8; 3], shape: ImageShape) -> Word {
        let int = self.types.int;
        let counts: Vec<Word> = offset[..shape.derivatives()]
            .iter()
            .map(|count| self.builder.constant_bit32(int, i32::from(*count) as u32))
            .collect();
        if let [count] = counts.as_slice() {
            return *count;
        }
        let vector = self.builder.type_vector(int, counts.len() as u32);
        self.builder.constant_composite(vector, counts)
    }

    /// `constant` in each of `count` components (or itself for one).
    pub(super) fn splat_constant(&mut self, constant: Word, component: Word, count: usize) -> Word {
        if count == 1 {
            return constant;
        }
        let vector = self.builder.type_vector(component, count as u32);
        self.builder
            .constant_composite(vector, vec![constant; count])
    }

    /// `condition` in each of `count` components (or itself for one): a select of vectors
    /// takes a vector of conditions before SPIR-V 1.4.
    pub(super) fn each(&mut self, condition: Word, count: usize) -> Result<Word, Error> {
        let boolean = self.builder.type_bool();
        self.gather_parts(boolean, vec![condition; count])
    }
}
