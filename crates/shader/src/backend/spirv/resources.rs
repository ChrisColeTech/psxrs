mod table_images;

use rspirv::dr::Operand;
use rspirv::spirv::{Decoration, StorageClass, Word};

use super::Emitter;
use crate::constants::DWORD_BYTES;
use crate::model::{Error, Operation, ValueId};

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

    /// Whether a program never stores to a buffer. Vulkan requires a graphics stage to say
    /// so, unless a device feature is on (VUID-RuntimeSpirv-NonWritable-06340 for a pixel
    /// stage, 06341 for a vertex stage).
    fn only_read(&self, buffer: ValueId) -> bool {
        let stores = |operation: &Operation| matches!(operation, Operation::StoreDword { resource, .. } if *resource == buffer);
        !self.program.block.iter().any(stores)
    }

    /// One variable per planned resource, bound as the plan says.
    pub(super) fn declare_resources(&mut self) -> Result<(), Error> {
        let analysis = self.analysis;
        let plan = &analysis.discovery.resources;
        let buffers = plan.buffers.iter();
        let buffers = buffers.map(|buffer| (buffer.value, buffer.descriptor_set, buffer.binding));
        let fetched = plan.fetched.iter();
        let fetched = fetched.map(|buffer| (buffer.value, buffer.descriptor_set, buffer.binding));
        let built = plan.built.iter().filter(|built| !built.sampler);
        let built = built.map(|buffer| (buffer.value, buffer.descriptor_set, buffer.binding));
        for (value, set, binding) in buffers.chain(fetched).chain(built) {
            let (block_pointer, _) = self.buffer_types();
            let variable =
                self.builder
                    .variable(block_pointer, None, StorageClass::StorageBuffer, None);
            self.bind(variable, value, set, binding);
            if self.only_read(value) {
                self.builder.decorate(variable, Decoration::NonWritable, []);
            }
        }
        let images = plan.images.iter();
        let images = images.map(|it| (it.value, it.shape, it.descriptor_set, it.binding));
        let built = plan.built_images.iter();
        let built = built.map(|it| (it.value, it.shape, it.descriptor_set, it.binding));
        for (value, shape, set, binding) in images.chain(built) {
            // The translator took the shape from the T#'s type field and the instruction.
            let fetched = self.fetched(value);
            let image_type = match (self.stored(value), self.atomic(value), fetched) {
                (_, true, _) => self.atomic_image_type(value, shape)?,
                (true, false, _) => self.storage_image_type(value, shape),
                (false, false, Some(_)) => self.subpass_image_type(value),
                (false, false, None) => self.bound_image_type(value, shape),
            };
            let pointer =
                self.builder
                    .type_pointer(None, StorageClass::UniformConstant, image_type);
            let variable =
                self.builder
                    .variable(pointer, None, StorageClass::UniformConstant, None);
            self.bind(variable, value, set, binding);
            if let Some(index) = fetched {
                let index = [Operand::LiteralBit32(index)];
                (self.builder).decorate(variable, Decoration::InputAttachmentIndex, index);
            }
        }
        let samplers = plan.samplers.iter();
        let samplers = samplers.map(|it| (it.value, it.descriptor_set, it.binding));
        let built = plan.built.iter().filter(|built| built.sampler);
        let built = built.map(|it| (it.value, it.descriptor_set, it.binding));
        for (value, set, binding) in samplers.chain(built) {
            let sampler_type = self.builder.type_sampler();
            let pointer =
                self.builder
                    .type_pointer(None, StorageClass::UniformConstant, sampler_type);
            let variable =
                self.builder
                    .variable(pointer, None, StorageClass::UniformConstant, None);
            self.bind(variable, value, set, binding);
        }
        self.declare_gds();
        self.declare_tables()
    }
}
