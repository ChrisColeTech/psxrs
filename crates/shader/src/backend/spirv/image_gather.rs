//! `image_gather4`: one channel of the four texels a bilinear filter reads, from level 0.
//! The console gives them in Vulkan's order, (0, 1), (1, 1), (1, 0), (0, 0) (both follow
//! D3D's `Gather`). And `image_get_lod`, the other read that isn't a filtered texel.

use rspirv::dr::Operand;
use rspirv::spirv::{Capability, ImageOperands, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ImageShape, ValueId};

impl Emitter<'_> {
    /// `OpImageQueryLod`: the clamped and the unclamped level, then two zeros (shadPS4 maps
    /// `IMAGE_GET_LOD` to the same query).
    pub(super) fn query_lod(&mut self, combined: Word, coordinate: Word) -> Result<Word, Error> {
        self.builder.capability(Capability::ImageQuery);
        let float = self.types.float;
        let pair = self.builder.type_vector(float, 2);
        let lod = (self.builder)
            .image_query_lod(pair, None, combined, coordinate)
            .map_err(backend_error)?;
        let zero = self.builder.constant_bit32(float, 0);
        let mut parts = Vec::with_capacity(4);
        for index in 0..2 {
            let part = self.builder.composite_extract(float, None, lod, [index]);
            parts.push(part.map_err(backend_error)?);
        }
        parts.extend([zero, zero]);
        let vec4 = self.types.vec4;
        (self.builder.composite_construct(vec4, None, parts)).map_err(backend_error)
    }

    /// `OpImageGather` of `channel`, or with a reference `OpImageDrefGather` (which gathers
    /// the outcomes of the compare).
    pub(super) fn gather(
        &mut self,
        combined: Word,
        coordinate: Word,
        channel: u8,
        compare: Option<ValueId>,
        offset: Option<[i8; 3]>,
        shape: ImageShape,
    ) -> Result<Word, Error> {
        if !matches!(shape, ImageShape::Plane | ImageShape::Layers) {
            let text = format!("a gather of a {shape:?} image is not emitted");
            return Err(Error::Spirv(text));
        }
        let (mask, extra) = match offset {
            Some(offset) => {
                let counts = self.texel_offset(offset, shape);
                (
                    Some(ImageOperands::CONST_OFFSET),
                    vec![Operand::IdRef(counts)],
                )
            }
            None => (None, Vec::new()),
        };
        let vec4 = self.types.vec4;
        if let Some(reference) = compare {
            let reference = self.float(reference)?;
            let builder = &mut self.builder;
            let gathered =
                builder.image_dref_gather(vec4, None, combined, coordinate, reference, mask, extra);
            return gathered.map_err(backend_error);
        }
        let component = self
            .builder
            .constant_bit32(self.types.word, u32::from(channel));
        let builder = &mut self.builder;
        let gathered =
            builder.image_gather(vec4, None, combined, coordinate, component, mask, extra);
        gathered.map_err(backend_error)
    }
}
