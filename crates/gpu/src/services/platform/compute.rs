//! Runs one compute module with any number of buffers and any number of groups: the PS5's
//! dispatches (`services/gfx10/dispatch`) and the compute tests. Each run copies its memories
//! in, waits for the device and copies them out.

use std::sync::Arc;

use ash::vk;

use super::compute_images::{BoundImage, ImageArray, image_kinds, write_nulls};

/// A run's images, its bindless tables' arrays (`ImageArray`) and its samplers.
pub(crate) type ImagesAndSamplers<'a, 'b> = (
    &'a mut [BoundImage<'b>],
    &'a [ImageArray],
    &'a [(u32, vk::Sampler)],
);
use super::compute_objects::Objects;
use super::context::Context;
use super::resources::{Commands, HostBuffer};
use crate::model::Error;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Storage,
    /// The word block.
    Uniform,
    /// A storage buffer the caller keeps between runs (the guest map, `guest_map_buffer.rs`):
    /// bound as it is, not copied; the binding's `memory` isn't used.
    Kept(vk::Buffer),
}

impl Kind {
    fn descriptor(self) -> vk::DescriptorType {
        match self {
            Self::Storage | Self::Kept(_) => vk::DescriptorType::STORAGE_BUFFER,
            Self::Uniform => vk::DescriptorType::UNIFORM_BUFFER,
        }
    }

    fn usage(self) -> vk::BufferUsageFlags {
        match self {
            Self::Storage | Self::Kept(_) => vk::BufferUsageFlags::STORAGE_BUFFER,
            Self::Uniform => vk::BufferUsageFlags::UNIFORM_BUFFER,
        }
    }
}

/// What a module reads or writes at a binding. A range inside a memory lets several bindings
/// name the same bytes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Binding {
    pub binding: u32,
    pub kind: Kind,
    /// Which memory, and the bytes of it.
    pub memory: usize,
    pub offset: u64,
    pub bytes: u64,
}

pub(crate) struct Compute {
    pub(super) context: Arc<Context>,
    commands: Commands,
    pub(super) gds: Option<HostBuffer>,
    /// Cut lane dispatches' group memory, the last the largest (`group_memory.rs`).
    pub(super) group_memory: Vec<HostBuffer>,
}

impl Compute {
    pub fn create(context: Arc<Context>) -> Result<Self, Error> {
        let commands = Commands::create(&context)?;
        Ok(Self {
            context,
            commands,
            gds: None,
            group_memory: Vec::new(),
        })
    }

    /// Dispatches `groups` with the memories as they are and returns them as they are after.
    pub fn run(
        &mut self,
        spirv: &[u32],
        bindings: &[Binding],
        memories: &[Vec<u8>],
        groups: [u32; 3],
    ) -> Result<Vec<Vec<u8>>, Error> {
        self.run_images(spirv, (bindings, memories), (&mut [], &[], &[]), groups)
    }

    /// As `run`, with images (`compute_images.rs`), bindless tables' arrays of them, and
    /// samplers, by binding, too. The samplers must live until it returns.
    pub fn run_images(
        &mut self,
        spirv: &[u32],
        (bindings, memories): (&[Binding], &[Vec<u8>]),
        (images, arrays, samplers): ImagesAndSamplers<'_, '_>,
        groups: [u32; 3],
    ) -> Result<Vec<Vec<u8>>, Error> {
        if !arrays.is_empty() && !self.context.supported.image_tables {
            let text = "a dispatch that binds a bindless table of images, on a device without \
                        arrays of them and null descriptors";
            return Err(Error::Unsupported(text.into()));
        }
        let mut buffers = Vec::new();
        for (index, bytes) in memories.iter().enumerate() {
            let copied = |binding: &&Binding| !matches!(binding.kind, Kind::Kept(_));
            let mut users = (bindings.iter().filter(copied)).filter(|it| it.memory == index);
            let usage = users.try_fold(vk::BufferUsageFlags::empty(), |usage, binding| {
                let end = binding.offset + binding.bytes;
                (end <= bytes.len() as u64).then(|| usage | binding.kind.usage())
            });
            let usage = usage.ok_or_else(|| Error::Driver("a binding past its memory".into()))?;
            let mut buffer = HostBuffer::create(&self.context, bytes.len() as u64, usage)?;
            buffer.bytes_mut()[..bytes.len()].copy_from_slice(bytes);
            buffers.push(buffer);
        }
        let buffer_kinds = bindings
            .iter()
            .map(|it| (it.binding, it.kind.descriptor(), 1));
        let image_kinds = image_kinds(images, arrays);
        let sampler = vk::DescriptorType::SAMPLER;
        let sampler_kinds = samplers.iter().map(|it| (it.0, sampler, 1));
        let kinds: Vec<_> = buffer_kinds
            .chain(image_kinds)
            .chain(sampler_kinds)
            .collect();
        let objects = Objects::create(&self.context, spirv, &kinds)?;
        for image in images.iter() {
            image.write(&self.context.device, objects.set);
        }
        write_nulls(&self.context.device, objects.set, images, arrays);
        for &(binding, handle) in samplers {
            let info = [vk::DescriptorImageInfo::default().sampler(handle)];
            let write = [vk::WriteDescriptorSet::default()
                .dst_set(objects.set)
                .dst_binding(binding)
                .descriptor_type(sampler)
                .image_info(&info)];
            // SAFETY: the set and the sampler are live, and no submitted work uses the set.
            unsafe { self.context.device.update_descriptor_sets(&write, &[]) };
        }
        for binding in bindings {
            let buffer = match binding.kind {
                Kind::Kept(buffer) => buffer,
                _ => (buffers.get(binding.memory).map(|it| it.buffer))
                    .ok_or_else(|| Error::Driver("a binding without a memory".into()))?,
            };
            let info = [vk::DescriptorBufferInfo::default()
                .buffer(buffer)
                .offset(binding.offset)
                .range(binding.bytes)];
            let write = [vk::WriteDescriptorSet::default()
                .dst_set(objects.set)
                .dst_binding(binding.binding)
                .descriptor_type(binding.kind.descriptor())
                .buffer_info(&info)];
            // SAFETY: the set and the buffer are live, and no submitted work uses the set.
            unsafe { self.context.device.update_descriptor_sets(&write, &[]) };
        }
        let device = &self.context.device;
        let [x, y, z] = groups;
        let written = [vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::SHADER_WRITE)
            .dst_access_mask(vk::AccessFlags::HOST_READ)];
        self.commands.run(None, None, |command| {
            // SAFETY: the command buffer is recording, and everything it names stays alive
            // until `run` has waited for the device.
            unsafe {
                let point = vk::PipelineBindPoint::COMPUTE;
                let sets = [objects.set];
                for image in images.iter_mut() {
                    image.before(device, command);
                }
                device.cmd_bind_pipeline(command, point, objects.pipeline);
                let work = super::in_flight::Work::Compute;
                super::in_flight::bound(command, work, objects.pipeline, (0, groups));
                device.cmd_bind_descriptor_sets(command, point, objects.layout, 0, &sets, &[]);
                device.cmd_dispatch(command, x, y, z);
                for image in images.iter_mut() {
                    image.after(command);
                }
                device.cmd_pipeline_barrier(
                    command,
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::PipelineStageFlags::HOST,
                    vk::DependencyFlags::empty(),
                    &written,
                    &[],
                    &[],
                );
            }
            Ok(())
        })?;
        let read = buffers.iter().zip(memories);
        Ok(read
            .map(|(buffer, bytes)| buffer.bytes()[..bytes.len()].to_vec())
            .collect())
    }
}
