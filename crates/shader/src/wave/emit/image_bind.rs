//! The image bindings of a wave-model module (`wave/images.rs`): each slot's image of float or
//! integer texels (sampled, or a storage image for a store, its format the bound view's) and its
//! sampler; and the check that the wave's T# and S# registers hold the words the dispatch
//! bound (`FLAG_DESCRIPTOR`), made before an image is read or written through them.

use rspirv::dr::Operand as Spv;
use rspirv::spirv::{Capability, Decoration, Dim, ImageFormat, Op, StorageClass, Word};

use super::Emitter;
use crate::constants::SAMPLER_DESCRIPTOR_DWORDS;
use crate::constants::wave::{
    FLAG_DESCRIPTOR, PARAM_SAMPLER_WORD, PARAM_SLOT_WORDS, PARAM_USER_WORDS,
};
use crate::model::{Error, ImageShape, TexelNumber};

/// SPIR-V's `Sampled` operand: an image read through a sampler or fetched, or a storage image.
const SAMPLED: u32 = 1;
const STORAGE: u32 = 2;

/// A slot's variables and types.
#[derive(Clone, Copy)]
pub(in crate::wave) struct SlotVars {
    pub image_type: Word,
    pub image: Word,
    pub sampler: Option<Word>,
}

impl Emitter<'_> {
    fn bound_variable(&mut self, ty: Word, binding: u32) -> Word {
        let b = &mut self.b;
        let pointer = b.type_pointer(None, StorageClass::UniformConstant, ty);
        let variable = b.variable(pointer, None, StorageClass::UniformConstant, None);
        b.decorate(variable, Decoration::DescriptorSet, [Spv::LiteralBit32(0)]);
        b.decorate(variable, Decoration::Binding, [Spv::LiteralBit32(binding)]);
        variable
    }

    /// The component type of texels that hold `number`.
    pub(super) fn texel_type(&mut self, number: TexelNumber) -> Word {
        match number {
            TexelNumber::Float => self.ty.f32,
            TexelNumber::Unsigned => self.ty.u32,
            TexelNumber::Signed => self.b.type_int(32, 1),
        }
    }

    /// Declares each slot's image of its texels' type, and its sampler.
    pub(super) fn declare_images(&mut self) {
        let plan = self.images;
        for image in &plan.images {
            let (dim, arrayed) = match image.shape {
                ImageShape::Line => (Dim::Dim1D, 0),
                ImageShape::LineLayers => (Dim::Dim1D, 1),
                ImageShape::Plane => (Dim::Dim2D, 0),
                ImageShape::Layers => (Dim::Dim2D, 1),
                ImageShape::Volume => (Dim::Dim3D, 0),
            };
            if dim == Dim::Dim1D {
                let capability = match image.stored {
                    true => Capability::Image1D,
                    false => Capability::Sampled1D,
                };
                (self.b).capability(capability);
            }
            let (f32, unknown) = (self.texel_type(image.number), ImageFormat::Unknown);
            let sampled = match image.stored {
                true => {
                    (self.b).capability(Capability::StorageImageWriteWithoutFormat);
                    STORAGE
                }
                false => SAMPLED,
            };
            let image_type = (self.b).type_image(f32, dim, 0, arrayed, 0, sampled, unknown, None);
            let variable = self.bound_variable(image_type, image.binding);
            let sampler = image.sampler.as_ref().map(|_| {
                let ty = self.b.type_sampler();
                self.bound_variable(ty, image.sampler_binding())
            });
            self.image_vars.push(SlotVars {
                image_type,
                image: variable,
                sampler,
            });
        }
    }

    /// Reports where an active lane's T# or S# registers aren't the words the slot bound.
    pub(super) fn check_descriptors(&mut self, slot: usize) -> Result<(), Error> {
        let instruction = self.instruction();
        let plan = self.images;
        let image = &plan.images[slot];
        let (words, sampled) = (image.texture_words() as u32, image.sampler.is_some());
        let mut runs = vec![(instruction.sources[1], 0, words)];
        if sampled {
            let count = SAMPLER_DESCRIPTOR_DWORDS as u32;
            runs.push((instruction.sources[2], PARAM_SAMPLER_WORD, count));
        }
        let first = PARAM_USER_WORDS + slot as u32 * PARAM_SLOT_WORDS;
        let mut differs = self.truth(false);
        for (operand, at, count) in runs {
            for index in 0..count {
                let held = self.read(self.next_operand(operand, index as u8)?)?;
                let place = self.u(first + at + index);
                let pointer = self.storage_word(self.io.params, place)?;
                let bound = self.load(pointer)?;
                let other = self.test(Op::INotEqual, held, bound)?;
                differs = self.test(Op::LogicalOr, differs, other)?;
            }
        }
        let active = self.active()?;
        let reported = self.test(Op::LogicalAnd, differs, active)?;
        let address = self.read_pair(instruction.sources[1])?;
        self.when(reported, |emitter| emitter.report(FLAG_DESCRIPTOR, address))
    }
}
