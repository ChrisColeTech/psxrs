//! A pixel program's image read at the own pixel of one of the draw's colour attachments
//! (`ShaderRegisters::fetched`, ISSREF item 6): a subpass input with the attachment's index,
//! read at the fragment (`OpImageRead` at 0, 0). On Apple GPUs the driver reads the colour
//! attachment in the shader, so the draw needs no copy of its target and the pass stays open.

use rspirv::spirv::{Capability, Dim, ImageFormat, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ValueId};

impl Emitter<'_> {
    /// The colour attachment the image is read from, if the draw reads it so.
    pub(super) fn fetched(&self, image: ValueId) -> Option<u32> {
        let images = &self.analysis.discovery.resources.images;
        let binding = images.iter().find(|it| it.value == image)?.binding;
        let fetched = &self.binary.registers.fetched;
        fetched
            .iter()
            .find(|(it, _)| *it == binding)
            .map(|(_, index)| *index)
    }

    /// The subpass input such an image is declared and loaded as.
    pub(super) fn subpass_image_type(&mut self, image: ValueId) -> Word {
        self.builder.capability(Capability::InputAttachment);
        let component = self.texel_component(image);
        let (dim, format) = (Dim::DimSubpassData, ImageFormat::Unknown);
        self.builder
            .type_image(component, dim, 0, 0, 0, 2, format, None)
    }

    /// The attachment's texel at the fragment, as floats.
    pub(super) fn fetch_own(&mut self, image: ValueId) -> Result<Word, Error> {
        let image_type = self.subpass_image_type(image);
        let variable = self.id(image)?;
        let load = self.builder.load(image_type, None, variable, None, []);
        let loaded = load.map_err(backend_error)?;
        let int = self.types.int;
        let zero = self.builder.constant_bit32(int, 0);
        let pair = self.builder.type_vector(int, 2);
        let origin = self.builder.constant_composite(pair, [zero, zero]);
        let texel = self.builder.type_vector(self.texel_component(image), 4);
        let read = self
            .builder
            .image_read(texel, None, loaded, origin, None, []);
        self.as_floats(read.map_err(backend_error)?, texel)
    }
}
