use rspirv::dr::Operand;
use rspirv::spirv::{Decoration, Dim, ImageFormat, StorageClass, Word};

use super::Emitter;
use crate::constants::{DWORD_BYTES, IMAGE_TYPE_2D, IMAGE_TYPE_SHIFT};
use crate::model::{Error, ValueId};

impl Emitter<'_> {
    fn bind(&mut self, variable: Word, value: ValueId, set: u32, binding: u32) {
        self.builder.decorate(
            variable,
            Decoration::DescriptorSet,
            [Operand::LiteralBit32(set)],
        );
        self.builder.decorate(
            variable,
            Decoration::Binding,
            [Operand::LiteralBit32(binding)],
        );
        self.ids[value.0 as usize] = Some(variable);
    }

    /// The storage-buffer block type (a runtime array of words) and its element pointer type.
    pub(super) fn buffer_types(&mut self) -> (Word, Word) {
        if let Some(types) = self.buffer_types {
            return types;
        }
        let word = self.types.word;
        let array = self.builder.type_runtime_array(word);
        self.builder.decorate(
            array,
            Decoration::ArrayStride,
            [Operand::LiteralBit32(DWORD_BYTES as u32)],
        );
        let block = self.builder.type_struct(vec![array]);
        self.builder.decorate(block, Decoration::Block, []);
        self.builder
            .member_decorate(block, 0, Decoration::Offset, [Operand::LiteralBit32(0)]);
        let block_pointer = self
            .builder
            .type_pointer(None, StorageClass::StorageBuffer, block);
        let element_pointer = self
            .builder
            .type_pointer(None, StorageClass::StorageBuffer, word);
        self.buffer_types = Some((block_pointer, element_pointer));
        (block_pointer, element_pointer)
    }

    /// One variable per planned resource, bound as the plan says.
    pub(super) fn declare_resources(&mut self) -> Result<(), Error> {
        let analysis = self.analysis;
        let plan = &analysis.discovery.resources;
        for buffer in &plan.buffers {
            let (block_pointer, _) = self.buffer_types();
            let variable =
                self.builder
                    .variable(block_pointer, None, StorageClass::StorageBuffer, None);
            self.bind(
                variable,
                buffer.value,
                buffer.descriptor_set,
                buffer.binding,
            );
        }
        for image in &plan.images {
            // The T#'s type field decides the image's shape. Without the words (a T# behind a
            // table the caller did not read) the caller must have said to assume 2D.
            match image.descriptor.map(|words| words[3] >> IMAGE_TYPE_SHIFT) {
                _ if self.binary.registers.assume_2d_images => {}
                Some(IMAGE_TYPE_2D) => {}
                Some(kind) => {
                    return Err(Error::Spirv(format!(
                        "image at {} has T# type {kind}; only 2D (9) is emitted",
                        image.location
                    )));
                }
                None => {
                    return Err(Error::Spirv(format!(
                        "the T# at {} was not supplied, so its image type is unknown",
                        image.location
                    )));
                }
            }
            let float = self.types.float;
            let image_type =
                self.builder
                    .type_image(float, Dim::Dim2D, 0, 0, 0, 1, ImageFormat::Unknown, None);
            let pointer =
                self.builder
                    .type_pointer(None, StorageClass::UniformConstant, image_type);
            let variable =
                self.builder
                    .variable(pointer, None, StorageClass::UniformConstant, None);
            self.bind(variable, image.value, image.descriptor_set, image.binding);
        }
        for sampler in &plan.samplers {
            let sampler_type = self.builder.type_sampler();
            let pointer =
                self.builder
                    .type_pointer(None, StorageClass::UniformConstant, sampler_type);
            let variable =
                self.builder
                    .variable(pointer, None, StorageClass::UniformConstant, None);
            self.bind(
                variable,
                sampler.value,
                sampler.descriptor_set,
                sampler.binding,
            );
        }
        Ok(())
    }
}
