//! Image atomics that return nothing: `OpImageTexelPointer` into a storage image of 32-bit
//! unsigned texels (`R32ui`, which Vulkan requires of an image atomic), then the atomic, inside
//! a branch that skips a texel outside the image as a store does (`image_stores.rs`).

use rspirv::spirv::{Capability, Dim, ImageFormat, Scope, SelectionControl, StorageClass, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ImageShape, Operation, TexelAtomic, ValueId, ValueKind};

impl Emitter<'_> {
    /// Whether the program combines texels of the image atomically.
    pub(super) fn atomic(&self, image: ValueId) -> bool {
        let atomic = |operation: &Operation| matches!(operation, Operation::AtomicTexel { image: at, .. } if *at == image);
        self.program.block.iter().any(atomic)
    }

    /// A storage image of `R32ui` texels. An image the program also stores floats to or reads
    /// has no rule: one variable has one type.
    pub(super) fn atomic_image_type(
        &mut self,
        image: ValueId,
        shape: ImageShape,
    ) -> Result<Word, Error> {
        if self.stored(image) {
            let text = format!(
                "image {} is stored to and used atomically: no rule",
                image.0
            );
            return Err(Error::Spirv(text));
        }
        let (dim, arrayed) = match shape {
            ImageShape::Plane => (Dim::Dim2D, 0),
            ImageShape::Layers => (Dim::Dim2D, 1),
            ImageShape::Volume => (Dim::Dim3D, 0),
            other => return Err(Error::Spirv(format!("an atomic on a {other:?} image"))),
        };
        let word = self.types.word;
        Ok(self
            .builder
            .type_image(word, dim, 0, arrayed, 0, 2, ImageFormat::R32ui, None))
    }

    pub(super) fn atomic_texel(
        &mut self,
        image: ValueId,
        coordinates: &[ValueId],
        (op, value): (TexelAtomic, ValueId),
        guard: Option<ValueId>,
    ) -> Result<(), Error> {
        let ValueKind::Image { shape, .. } = self.program.value(image)?.kind else {
            return Err(Error::Spirv(format!("value {} is not an image", image.0)));
        };
        let image_type = self.atomic_image_type(image, shape)?;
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
        let value = self.id(value)?;
        let word = self.types.word;
        let pointer = self.builder.type_pointer(None, StorageClass::Image, word);
        let zero = self.builder.constant_bit32(word, 0);
        let scope = self.builder.constant_bit32(word, Scope::Device as u32);
        let (then, merge) = (self.builder.id(), self.builder.id());
        let builder = &mut self.builder;
        builder
            .selection_merge(merge, SelectionControl::NONE)
            .map_err(backend_error)?;
        (builder.branch_conditional(condition, then, merge, [])).map_err(backend_error)?;
        builder.begin_block(Some(then)).map_err(backend_error)?;
        let texel = (builder.image_texel_pointer(pointer, None, variable, at, zero))
            .map_err(backend_error)?;
        let (memory, semantics) = (scope, zero);
        let applied = match op {
            TexelAtomic::Add => builder.atomic_i_add(word, None, texel, memory, semantics, value),
            TexelAtomic::Subtract => {
                builder.atomic_i_sub(word, None, texel, memory, semantics, value)
            }
            TexelAtomic::SignedMin => {
                builder.atomic_s_min(word, None, texel, memory, semantics, value)
            }
            TexelAtomic::UnsignedMin => {
                builder.atomic_u_min(word, None, texel, memory, semantics, value)
            }
            TexelAtomic::SignedMax => {
                builder.atomic_s_max(word, None, texel, memory, semantics, value)
            }
            TexelAtomic::UnsignedMax => {
                builder.atomic_u_max(word, None, texel, memory, semantics, value)
            }
            TexelAtomic::And => builder.atomic_and(word, None, texel, memory, semantics, value),
            TexelAtomic::Or => builder.atomic_or(word, None, texel, memory, semantics, value),
            TexelAtomic::Xor => builder.atomic_xor(word, None, texel, memory, semantics, value),
        };
        applied.map_err(backend_error)?;
        builder.branch(merge).map_err(backend_error)?;
        builder.begin_block(Some(merge)).map_err(backend_error)?;
        Ok(())
    }
}
