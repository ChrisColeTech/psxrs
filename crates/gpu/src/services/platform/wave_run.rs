//! Runs a wave-model module (`shader::compile_wave`): its pipeline kept per module, its user
//! words, the T#s and S#s it binds, and an empty status bound with the page table of the
//! guest's memory (`wave_memory.rs`), the GDS, and its images and samplers (held by the render
//! device, `render/stored.rs`); one dispatch waited for. The module reads and writes guest
//! memory itself, so nothing is copied back; a flag the module set in the status words is
//! refused by name (`wave_status.rs`).

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;
use os::sections::GuestSections;
use shader::wave_layout::{
    GDS_BINDING, MAP_BINDING, PARAM_WORDS, PARAMS_BINDING, STATUS_BINDING, STATUS_WORDS,
};

use super::compute_images::{BoundImage, image_kinds};
use super::compute_objects::Objects;
use super::context::Context;
use super::resources::{Commands, HostBuffer};
use super::wave_memory::WaveMemory;
use super::wave_status::status_flags;
use crate::model::Error;
use crate::services::renderer::wave_time;

/// One dispatch of a wave-model module.
pub(crate) struct WaveDispatch<'a> {
    /// Names the module's pipeline across dispatches.
    pub key: u64,
    pub spirv: &'a [u32],
    pub invocations: u32,
    pub shared_bytes: u32,
    /// The words the params binding holds: the user data, then each image slot's T# and S#.
    pub params: &'a [u32],
    pub groups: [u32; 3],
    /// The GDS's buffer, for a module that uses it.
    pub gds: Option<vk::Buffer>,
}

/// A dispatch's images and its samplers by binding.
pub(crate) type WaveImages<'a, 'b> = (&'a mut [BoundImage<'b>], &'a [(u32, vk::Sampler)]);

pub(crate) struct WaveRunner {
    context: Arc<Context>,
    commands: Commands,
    memory: WaveMemory,
    pipelines: HashMap<u64, Objects>,
    params: HostBuffer,
    status: HostBuffer,
}

const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;

impl WaveRunner {
    /// Refused by name on a device whose subgroups aren't 32 invocations with ballots and
    /// shuffles, or that can't read guest memory by address.
    pub fn create(context: Arc<Context>) -> Result<Self, Error> {
        if !context.supported.subgroups_of_32 {
            let text = "the wave model runs a wave as two subgroups of 32, and the device's \
                        subgroups aren't 32 invocations with ballots and shuffles";
            return Err(Error::Unsupported(text.into()));
        }
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let params = HostBuffer::create(&context, u64::from(PARAM_WORDS) * 4, usage)?;
        let status = HostBuffer::create(&context, u64::from(STATUS_WORDS) * 4, usage)?;
        Ok(Self {
            commands: Commands::create(&context)?,
            memory: WaveMemory::create(Arc::clone(&context))?,
            pipelines: HashMap::new(),
            params,
            status,
            context,
        })
    }

    fn fits(&self, run: &WaveDispatch<'_>) -> Result<(), Error> {
        let limits = &self.context.properties.limits;
        if run.shared_bytes > limits.max_compute_shared_memory_size {
            return Err(Error::Unsupported(format!(
                "the wave model's {} bytes of workgroup memory, past the device's {}",
                run.shared_bytes, limits.max_compute_shared_memory_size
            )));
        }
        if run.invocations > limits.max_compute_work_group_invocations
            || run.invocations > limits.max_compute_work_group_size[0]
        {
            return Err(Error::Unsupported(format!(
                "the wave model's groups of {} invocations, past the device's limits",
                run.invocations
            )));
        }
        Ok(())
    }

    /// Runs one dispatch over the guest's memory as `sections` holds it, with its images, and
    /// waits for it.
    pub fn run(
        &mut self,
        run: &WaveDispatch<'_>,
        sections: &dyn GuestSections,
        (images, samplers): WaveImages<'_, '_>,
    ) -> Result<(), Error> {
        self.fits(run)?;
        let mut watch = wave_time::Timeline::new(run.key, run.groups, images.len());
        let (table, table_bytes) = self.memory.sync(sections)?;
        watch.mark(wave_time::Phase::Synced);
        let mut kinds = vec![(PARAMS_BINDING, STORAGE, 1), (MAP_BINDING, STORAGE, 1)];
        kinds.push((STATUS_BINDING, STORAGE, 1));
        if run.gds.is_some() {
            kinds.push((GDS_BINDING, STORAGE, 1));
        }
        kinds.extend(image_kinds(images, &[]));
        let sampler = vk::DescriptorType::SAMPLER;
        kinds.extend(samplers.iter().map(|it| (it.0, sampler, 1)));
        if !self.pipelines.contains_key(&run.key) {
            let objects = Objects::create(&self.context, run.spirv, &kinds)?;
            self.pipelines.insert(run.key, objects);
        }
        let objects = self.pipelines.get(&run.key);
        let objects = objects.ok_or_else(|| Error::Driver("a pipeline was not kept".into()))?;
        let words = self.params.bytes_mut();
        words.fill(0);
        for (at, word) in run.params.iter().take(PARAM_WORDS as usize).enumerate() {
            words[at * 4..at * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        self.status.bytes_mut().fill(0);
        let mut buffers = vec![
            (PARAMS_BINDING, self.params.buffer, self.params.size),
            (MAP_BINDING, table, table_bytes),
            (STATUS_BINDING, self.status.buffer, self.status.size),
        ];
        if let Some(gds) = run.gds {
            buffers.push((GDS_BINDING, gds, vk::WHOLE_SIZE));
        }
        let device = &self.context.device;
        for (binding, buffer, bytes) in buffers {
            let info = [vk::DescriptorBufferInfo::default()
                .buffer(buffer)
                .offset(0)
                .range(bytes)];
            let write = [vk::WriteDescriptorSet::default()
                .dst_set(objects.set)
                .dst_binding(binding)
                .descriptor_type(STORAGE)
                .buffer_info(&info)];
            // SAFETY: the set and the buffer are live, and no submitted work uses the set: every
            // dispatch is waited for.
            unsafe { device.update_descriptor_sets(&write, &[]) };
        }
        for image in images.iter() {
            image.write(device, objects.set);
        }
        for &(binding, handle) in samplers {
            let info = [vk::DescriptorImageInfo::default().sampler(handle)];
            let write = [vk::WriteDescriptorSet::default()
                .dst_set(objects.set)
                .dst_binding(binding)
                .descriptor_type(sampler)
                .image_info(&info)];
            // SAFETY: the set and the sampler are live, and no submitted work uses the set.
            unsafe { device.update_descriptor_sets(&write, &[]) };
        }
        let (pipeline, layout, set) = (objects.pipeline, objects.layout, objects.set);
        watch.mark(wave_time::Phase::SetUp);
        let [x, y, z] = run.groups;
        let written = [vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::SHADER_WRITE)
            .dst_access_mask(vk::AccessFlags::HOST_READ)];
        let ran = self.commands.run(None, None, |command| {
            // SAFETY: the command buffer is recording, and everything it names stays alive
            // until `run` has waited for the device.
            unsafe {
                for image in images.iter_mut() {
                    image.before(device, command);
                }
                let point = vk::PipelineBindPoint::COMPUTE;
                device.cmd_bind_pipeline(command, point, pipeline);
                device.cmd_bind_descriptor_sets(command, point, layout, 0, &[set], &[]);
                device.cmd_dispatch(command, x, y, z);
                for image in images.iter_mut() {
                    image.after(command);
                }
                let (from, to) = (
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::PipelineStageFlags::HOST,
                );
                let flags = vk::DependencyFlags::empty();
                device.cmd_pipeline_barrier(command, from, to, flags, &written, &[], &[]);
            }
            Ok(())
        });
        let timing = self.commands.take_timing();
        watch.mark(wave_time::Phase::Submitted);
        watch.runner(timing.and_then(|it| it.gpu));
        ran?;
        status_flags(self.status.bytes())
    }
}
