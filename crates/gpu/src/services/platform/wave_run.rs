//! Runs a wave-model module (`shader::compile_wave`): its pipeline kept per module, its user
//! words, the T#s and S#s it binds, and the stream's status bound with the page table of the
//! guest's memory (`wave_memory.rs`), the GDS, and its images and samplers (held by the render
//! device, `render/stored.rs`). Dispatches without images go into the stream's open run and
//! are sent with no wait (`wave_stream.rs`); one with images runs alone and is waited for. The
//! module reads and writes guest memory itself, so nothing is copied back; a flag the module
//! set in the status words is refused by name (`wave_status.rs`) when its run retires.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;
use os::sections::GuestSections;
use shader::wave_layout::{GDS_BINDING, MAP_BINDING, PARAMS_BINDING, STATUS_BINDING};

use super::compute_images::{BoundImage, image_kinds};
use super::compute_objects::Objects;
use super::context::Context;
use super::in_flight::Work;
use super::wave_bank::WaveBank;
use super::wave_flight::WaveFlight;
use super::wave_memory::WaveMemory;
use crate::model::Error;
use crate::services::measured::dispatch_cost::{Part, scope};
use crate::services::renderer::wave_time;

#[path = "wave_batch.rs"]
mod batch;
#[path = "wave_gds.rs"]
mod gds;
#[path = "wave_lane.rs"]
mod lane;
#[path = "wave_queued.rs"]
mod queued;

use batch::{Described, PARAMS, STORAGE, between, write_buffers, write_samplers};
pub(super) use batch::{stream_barrier, to_host};
pub(crate) use lane::{LaneDispatch, LaneRan, LaneRange};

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
    /// The GDS's buffer, for a module that uses it, and what it may write in guest memory:
    /// ranges, or `None` for any (`wave_stream_writes.rs`).
    pub gds: Option<vk::Buffer>,
    pub writes: Option<&'a [(u64, u64)]>,
}

/// A dispatch's images and its samplers by binding.
pub(crate) type WaveImages<'a, 'b> = (&'a mut [BoundImage<'b>], &'a [(u32, vk::Sampler)]);

pub(crate) struct WaveRunner {
    context: Arc<Context>,
    memory: WaveMemory,
    pipelines: HashMap<u64, Objects>,
    /// What each pipeline's set was last written with.
    described: HashMap<u64, Described>,
    /// The retirement each pipeline's set was last recorded after (`WaveStream::retired`).
    used: HashMap<u64, u64>,
    /// The runs recorded and sent, shared with the host's reads of guest memory.
    flight: Arc<WaveFlight>,
    /// Where a new module's pipeline comes from: built at boot, or made then.
    bank: Arc<WaveBank>,
    lane: Option<lane::LaneParts>, // lane dispatches' pipelines, sets, rings (`wave_lane.rs`)
}

impl WaveRunner {
    /// Runs one dispatch over the guest's memory as `sections` holds it, with its images. One
    /// with images, or not `defer`red, is waited for; one without goes into the open run.
    pub fn run(
        &mut self,
        run: &WaveDispatch<'_>,
        sections: &dyn GuestSections,
        (images, samplers): WaveImages<'_, '_>,
        defer: bool,
    ) -> Result<(), Error> {
        let _prepare = scope(Part::Prepare);
        self.fits(run)?;
        let mut watch = wave_time::Timeline::new(run.key, run.groups, images.len());
        let alone = !defer || !images.is_empty() || wave_time::alone();
        let moved = !self.memory.current(sections);
        // The page table changes: nothing may use it.
        if moved {
            super::because("memory moved");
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
        // The set is written again: no run recorded or sent since the last retirement uses it.
        let busy = self.used.get(&run.key) == Some(&self.flight.retired());
        if busy && (!described || !images.is_empty() || !samplers.is_empty()) {
            super::because("wave set busy");
            self.settle()?;
        }
        let imported = (moved || !described).then(|| self.memory.ranges());
        let mut held = {
            let _lock = scope(Part::FlightLock);
            self.flight.lock()
        };
        let record = scope(Part::Record);
        let stream = held.as_mut();
        let stream = stream.ok_or_else(|| Error::Driver("the wave stream was not made".into()))?;
        if let Some(imported) = imported {
            stream.imported = imported;
        }
        if stream.full() {
            stream.send()?;
        }
        let command = stream.command()?;
        if (stream.order).before_whole(self.context.orders_by_range, stream.opened) {
            between(&self.context.device, command);
        }
        let offset = stream.place(run.params)?;
        stream.checked.push(run.key);
        stream.writes.add(run.writes);
        stream.writes.read(None);
        self.used.insert(run.key, stream.retired);
        let objects = self.pipelines.get(&run.key);
        let objects = objects.ok_or_else(|| Error::Driver("a pipeline was not kept".into()))?;
        let device = &self.context.device;
        if !described {
            let mut buffers = vec![
                (PARAMS_BINDING, stream.ring.buffer, stream.ring.size),
                (MAP_BINDING, table, table_bytes),
                (STATUS_BINDING, stream.status.buffer, stream.status.size),
            ];
            buffers.extend(run.gds.map(|gds| (GDS_BINDING, gds, vk::WHOLE_SIZE)));
            write_buffers(device, objects.set, &buffers);
            self.described.insert(run.key, wanted);
        }
        for image in images.iter() {
            image.write(device, objects.set);
        }
        write_samplers(device, objects.set, samplers);
        let (pipeline, layout, set) = (objects.pipeline, objects.layout, objects.set);
        watch.mark(wave_time::Phase::SetUp);
        let [x, y, z] = run.groups;
        for image in images.iter_mut() {
            image.before(device, command);
        }
        let point = vk::PipelineBindPoint::COMPUTE;
        // SAFETY: the command buffer is recording, and everything it names stays alive until
        // the run retires (pieces and sets change only after `settle`).
        unsafe {
            device.cmd_bind_pipeline(command, point, pipeline);
            super::in_flight::bound(command, Work::Wave, pipeline, (run.key, run.groups));
            device.cmd_bind_descriptor_sets(command, point, layout, 0, &[set], &[offset]);
            device.cmd_dispatch(command, x, y, z);
        }
        for image in images.iter_mut() {
            image.after(command);
        }
        between(device, command);
        drop(held);
        drop(record);
        watch.mark(wave_time::Phase::Submitted);
        if alone || super::wave_stream::checking() || super::wave_program_times::wanted() {
            super::because("wave alone");
            let gpu = self.settle()?;
            super::wave_program_times::add("wave", run.key, run.groups, gpu);
            watch.runner(gpu);
        }
        Ok(())
    }
}
