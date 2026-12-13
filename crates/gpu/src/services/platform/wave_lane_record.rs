//! The commands of one lane dispatch (`wave_lane.rs`): its set written, the copies of the
//! ranges not bound in place made before it, the dispatch, and the stored copies made back
//! after it, each step ordered after the one before as the queue orders the console's.

use std::borrow::Cow;
use std::sync::Arc;

use ash::vk;

use super::super::super::wave_bank::Kinds;
use super::super::batch::{STORAGE, between, write_samplers};
use super::super::{WaveImages, WaveRunner};
use super::copies::{copy_back, copy_in};
use super::places::Place;
use super::{LaneDispatch, LaneRan};
use crate::model::Error;
use crate::services::platform::in_flight::probe;
use crate::services::platform::wave_order::{Order, Touches};
use crate::services::platform::wave_stream::WaveStream;

#[path = "wave_lane_coverage.rs"]
mod coverage;

impl WaveRunner {
    /// Place and bind only in the run whose command buffer is recording.
    pub(super) fn record(
        &mut self,
        stream: &mut WaveStream,
        command: vk::CommandBuffer,
        run: &LaneDispatch<'_>,
        (set, kinds): (vk::DescriptorSet, &Kinds),
        (images, samplers): WaveImages<'_, '_>,
    ) -> Result<LaneRan, Error> {
        let context = Arc::clone(&self.context);
        let device = &context.device;
        let places = &self.places(run, stream)[..];
        let parts = self.parts()?;
        coverage::check(
            run.ranges,
            places,
            parts.scratch_bytes(),
            &context.properties.limits,
        )
        // Placement remembers copies before copy_in records them.
        .inspect_err(|_| parts.kept.clear())?;
        let scratch = parts.scratch.buffer;
        let (mut direct, mut copied) = (0, 0);
        let mut words = run
            .words
            .map(|(binding, words)| (binding, Cow::Borrowed(words)));
        for (range, place) in run.ranges.iter().zip(places) {
            let (buffer, offset, bytes) = match place {
                Place::Direct {
                    buffer,
                    offset,
                    size,
                    before,
                } => {
                    direct += 1;
                    if *before > 0 {
                        let block = words.as_mut().map(|(_, it)| it.to_mut().as_mut_slice());
                        coverage::prefix(range, *before, block)
                            .inspect_err(|_| parts.kept.clear())?;
                    }
                    (*buffer, *offset, *size)
                }
                Place::Copied {
                    slot, size, filled, ..
                }
                | Place::Kept { slot, size, filled } => {
                    copied += 1;
                    let bytes = if *filled { *size } else { range.bytes };
                    (scratch, *slot, bytes)
                }
            };
            write_buffer(
                device,
                set,
                (range.binding, STORAGE),
                (buffer, offset, bytes),
            );
        }
        if let Some((binding, words)) = words {
            let uniform = vk::DescriptorType::UNIFORM_BUFFER;
            write_buffer(device, set, (binding, uniform), parts.word_slot(&words));
        }
        for (binding, buffer) in run.gds.into_iter().chain(run.group) {
            write_buffer(device, set, (binding, STORAGE), (buffer, 0, vk::WHOLE_SIZE));
        }
        for image in images.iter() {
            image.write(device, set);
        }
        write_samplers(device, set, samplers);
        let key = (run.key, kinds.clone());
        let objects = parts.pipelines.get(&key);
        let objects = objects.ok_or_else(|| Error::Driver("a pipeline was not kept".into()))?;
        let (pipeline, layout) = (objects.pipeline, objects.layout);
        stream.count();
        let by_range = context.orders_by_range;
        let [reads, writes] = ranges(run);
        let whole = run.gds.is_some() || run.group.is_some() || !images.is_empty();
        let touches = Touches {
            reads: &reads,
            writes: &writes,
            whole,
        };
        if stream.order.before_lane(by_range, stream.opened, &touches) {
            between(device, command);
        }
        copy_in(device, command, scratch, places);
        for image in images.iter_mut() {
            image.before(device, command);
        }
        let point = vk::PipelineBindPoint::COMPUTE;
        let [x, y, z] = run.groups;
        // SAFETY: the command buffer is recording, and everything it names stays alive until
        // its run retires (the parts' sets and slots are freed only with nothing in flight).
        unsafe {
            device.cmd_bind_pipeline(command, point, pipeline);
            let work = crate::services::platform::in_flight::Work::Lane;
            crate::services::platform::in_flight::bound(
                command,
                work,
                pipeline,
                (run.key, run.groups),
            );
            device.cmd_bind_descriptor_sets(command, point, layout, 0, &[set], &[]);
            device.cmd_dispatch(command, x, y, z);
        }
        if stream.crossings.enabled() {
            for (range, place) in run.ranges.iter().zip(places) {
                if let Place::Direct { buffer, .. } = place {
                    stream.used_import(*buffer, range.address, range.bytes);
                }
            }
        }
        if probe::enabled() {
            probe::lane(
                command,
                coverage::describe(run, places, stream.opened, scratch),
            );
        }
        for image in images.iter_mut() {
            image.after(command);
        }
        let stored = (run.ranges.iter()).zip(places).filter(|(it, _)| it.stored);
        let back: Vec<&Place> = stored.clone().map(|(_, place)| place).collect();
        copy_back(device, command, scratch, &back);
        if Order::after_lane(by_range) {
            between(device, command);
        }
        // Its writes are bounded by its stored bindings: the host's reads there wait for its
        // run, and the write watch is told of them when it retires (`wave_stream_writes.rs`);
        // its reads by all its bindings, which the host's writes wait for.
        for range in run.ranges {
            let bytes = range.padded.unwrap_or(0).max(range.bytes);
            stream.writes.read(Some((range.address, bytes)));
        }
        for (range, _) in stored {
            stream.writes.stored(range.address, range.bytes);
        }
        Ok(LaneRan {
            direct,
            copied,
            gpu: None,
        })
    }
}

/// A lane dispatch's read ranges (all its bindings, padded) and stored ones, as the write
/// watch is told of them below.
fn ranges(run: &LaneDispatch<'_>) -> [Spans; 2] {
    let read =
        |range: &super::LaneRange| (range.address, range.padded.unwrap_or(0).max(range.bytes));
    let reads = run.ranges.iter().map(read).collect();
    let stored = run.ranges.iter().filter(|it| it.stored);
    [reads, stored.map(|it| (it.address, it.bytes)).collect()]
}

/// Ranges as `(address, bytes)`.
type Spans = Vec<(u64, u64)>;

fn write_buffer(
    device: &ash::Device,
    set: vk::DescriptorSet,
    (binding, kind): (u32, vk::DescriptorType),
    (buffer, offset, bytes): (vk::Buffer, u64, u64),
) {
    let info = [vk::DescriptorBufferInfo::default()
        .buffer(buffer)
        .offset(offset)
        .range(bytes)];
    let write = [vk::WriteDescriptorSet::default()
        .dst_set(set)
        .dst_binding(binding)
        .descriptor_type(kind)
        .buffer_info(&info)];
    // SAFETY: the set is this dispatch's alone, not yet recorded, and the buffer is live.
    unsafe { device.update_descriptor_sets(&write, &[]) };
}
