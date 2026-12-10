//! Runs a wave-model module (`shader::compile_wave`): its pipeline kept per module, its user
//! words, the T#s and S#s it binds, and an empty status bound with the page table of the
//! guest's memory (`wave_memory.rs`), the GDS, and its images and samplers (held by the render
//! device, `render/stored.rs`); a run of dispatches without images is waited for once
//! (`wave_batch.rs`). The module reads and writes guest memory itself, so nothing is copied
//! back; a flag the module set in the status words is refused by name (`wave_status.rs`).

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;
use os::sections::GuestSections;
use shader::wave_layout::{GDS_BINDING, MAP_BINDING, PARAMS_BINDING, STATUS_BINDING, STATUS_WORDS};

use super::compute_images::{BoundImage, image_kinds};
use super::compute_objects::Objects;
use super::context::Context;
use super::resources::{Commands, HostBuffer};
use super::wave_bank::WaveBank;
use super::wave_memory::WaveMemory;
use crate::model::Error;
use crate::services::renderer::wave_time;
use crate::services::worker_pool::WorkerPool;

#[path = "wave_batch.rs"]
mod batch;
#[path = "wave_lane.rs"]
mod lane;
#[path = "wave_lane_parts.rs"]
mod lane_parts;
#[path = "wave_queued.rs"]
mod queued;

use batch::{Batch, Described, PARAMS, STORAGE, between, write_buffers};
pub(crate) use lane::{LaneDispatch, LaneRange};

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
    /// What each pipeline's set was last written with.
    described: HashMap<u64, Described>,
    batch: Batch,
    status: HostBuffer,
    /// The guest ranges the queued labels and copies write (`wave_queued.rs`), told at settle.
    /// A label's word with its range; `None` for a copy's.
    queued_writes: Vec<(u64, u64, Option<u32>)>,
    /// Where a new module's pipeline comes from: built at boot, or made then.
    bank: Arc<WaveBank>,
    /// The lane-path dispatches' pipelines, sets and rings (`wave_lane.rs`), once one runs.
    lane: Option<lane_parts::LaneParts>,
}

impl WaveRunner {
    /// Refused by name on a device whose subgroups aren't 32 invocations with ballots and
    /// shuffles, or that can't read guest memory by address. New modules' pipelines come from
    /// `bank` (`wave_bank.rs`).
    pub fn create(context: Arc<Context>, bank: Option<Arc<WaveBank>>) -> Result<Self, Error> {
        if !context.supported.subgroups_of_32 {
            let text = "the wave model runs a wave as two subgroups of 32, and the device's \
                        subgroups aren't 32 invocations with ballots and shuffles";
            return Err(Error::Unsupported(text.into()));
        }
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let status = HostBuffer::create(&context, u64::from(STATUS_WORDS) * 4, usage)?;
        Ok(Self {
            commands: Commands::create(&context)?,
            memory: WaveMemory::create(Arc::clone(&context))?,
            pipelines: HashMap::new(),
            described: HashMap::new(),
            batch: Batch::create(&context)?,
            status,
            queued_writes: Vec::new(),
            // Without one, no workers and no store: each pipeline is made at its dispatch.
            bank: bank
                .unwrap_or_else(|| WaveBank::new(&context, Arc::new(WorkerPool::new(0, "")), None)),
            lane: None,
            context,
        })
    }

    /// Runs one dispatch over the guest's memory as `sections` holds it, with its images. One
    /// with images is waited for; one without (`defer`) may be put off, recorded after the
    /// ones before it, until `settle` (`wave_batch.rs`).
    pub fn run(
        &mut self,
        run: &WaveDispatch<'_>,
        sections: &dyn GuestSections,
        (images, samplers): WaveImages<'_, '_>,
        defer: bool,
    ) -> Result<(), Error> {
        self.fits(run)?;
        let mut watch = wave_time::Timeline::new(run.key, run.groups, images.len());
        let alone = !defer || !images.is_empty();
        if alone || self.batch.full() || !self.memory.current(sections) {
            self.settle()?;
        }
        let (table, table_bytes) = self.memory.sync(sections)?;
        watch.mark(wave_time::Phase::Synced);
        let mut kinds = vec![(PARAMS_BINDING, PARAMS, 1), (MAP_BINDING, STORAGE, 1)];
        kinds.push((STATUS_BINDING, STORAGE, 1));
        if run.gds.is_some() {
            kinds.push((GDS_BINDING, STORAGE, 1));
        }
        kinds.extend(image_kinds(images, &[]));
        let sampler = vk::DescriptorType::SAMPLER;
        kinds.extend(samplers.iter().map(|it| (it.0, sampler, 1)));
        if !self.pipelines.contains_key(&run.key) {
            let objects = self.bank.take(run.spirv, &kinds)?;
            self.pipelines.insert(run.key, objects);
        }
        let wanted: Described = (table, table_bytes, run.gds);
        let described = self.described.get(&run.key) == Some(&wanted);
        if !described {
            // The set is written again: nothing recorded may still use it.
            self.settle()?;
        }
        let offset = self.batch.place(run.params)?;
        let first = self.batch.queued == 1;
        let objects = self.pipelines.get(&run.key);
        let objects = objects.ok_or_else(|| Error::Driver("a pipeline was not kept".into()))?;
        let device = &self.context.device;
        if !described {
            let mut buffers = vec![
                (PARAMS_BINDING, self.batch.ring.buffer, self.batch.ring.size),
                (MAP_BINDING, table, table_bytes),
                (STATUS_BINDING, self.status.buffer, self.status.size),
            ];
            buffers.extend(run.gds.map(|gds| (GDS_BINDING, gds, vk::WHOLE_SIZE)));
            write_buffers(device, objects.set, &buffers);
            self.described.insert(run.key, wanted);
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
            // SAFETY: the set and the sampler are live, and no recorded work uses the set: a
            // dispatch with images runs alone.
            unsafe { device.update_descriptor_sets(&write, &[]) };
        }
        let (pipeline, layout, set) = (objects.pipeline, objects.layout, objects.set);
        watch.mark(wave_time::Phase::SetUp);
        let command = match first {
            true => {
                self.status.bytes_mut().fill(0);
                let begun = self.commands.begin();
                begun.inspect_err(|_| self.batch.queued = 0)?
            }
            false => self.commands.buffer,
        };
        let [x, y, z] = run.groups;
        for image in images.iter_mut() {
            image.before(device, command);
        }
        let point = vk::PipelineBindPoint::COMPUTE;
        // SAFETY: the command buffer is recording, and everything it names stays alive until
        // `settle` has waited for the device.
        unsafe {
            device.cmd_bind_pipeline(command, point, pipeline);
            device.cmd_bind_descriptor_sets(command, point, layout, 0, &[set], &[offset]);
            device.cmd_dispatch(command, x, y, z);
        }
        for image in images.iter_mut() {
            image.after(command);
        }
        between(device, command);
        watch.mark(wave_time::Phase::Submitted);
        if alone {
            let gpu = self.settle()?;
            watch.runner(gpu);
        }
        Ok(())
    }
}
