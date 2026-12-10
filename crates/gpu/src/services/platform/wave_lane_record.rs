//! The commands of one lane dispatch (`wave_lane.rs`): its set written, the copies of the
//! ranges not bound in place made before it, the dispatch, and the stored copies made back
//! after it, each step ordered after the one before as the queue orders the console's.

use std::sync::Arc;

use ash::vk;

use super::super::super::wave_bank::Kinds;
use super::super::batch::{STORAGE, between};
use super::super::{WaveImages, WaveRunner};
use super::copies::{copy_back, copy_in};
use super::places::Place;
use super::{LaneDispatch, LaneRan};
use crate::model::Error;

impl WaveRunner {
    /// Writes `set` for `run` and records it: the batch's command buffer is begun by its first.
    pub(super) fn record(
        &mut self,
        run: &LaneDispatch<'_>,
        (set, kinds): (vk::DescriptorSet, &Kinds),
        places: &[Place],
        (images, samplers): WaveImages<'_, '_>,
    ) -> Result<LaneRan, Error> {
        let context = Arc::clone(&self.context);
        let device = &context.device;
        let parts = self.parts()?;
        let scratch = parts.scratch.buffer;
        let (mut direct, mut copied) = (0, 0);
        for (range, place) in run.ranges.iter().zip(places) {
            let (buffer, offset, bytes) = match place {
                Place::Direct(buffer, offset) => {
                    direct += 1;
                    (*buffer, *offset, range.bytes)
                }
                Place::Copied {
                    slot, size, filled, ..
                } => {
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
        if let Some((binding, words)) = run.words {
            let uniform = vk::DescriptorType::UNIFORM_BUFFER;
            write_buffer(device, set, (binding, uniform), parts.word_slot(words));
        }
        if let Some((binding, gds)) = run.gds {
            write_buffer(device, set, (binding, STORAGE), (gds, 0, vk::WHOLE_SIZE));
        }
        for image in images.iter() {
            image.write(device, set);
        }
        for &(binding, handle) in samplers {
            let info = [vk::DescriptorImageInfo::default().sampler(handle)];
            let write = [vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(binding)
                .descriptor_type(vk::DescriptorType::SAMPLER)
                .image_info(&info)];
            // SAFETY: the set is this dispatch's alone, and the sampler is live.
            unsafe { device.update_descriptor_sets(&write, &[]) };
        }
        let key = (run.key, kinds.clone());
        let objects = parts.pipelines.get(&key);
        let objects = objects.ok_or_else(|| Error::Driver("a pipeline was not kept".into()))?;
        let (pipeline, layout) = (objects.pipeline, objects.layout);
        let first = self.batch.queued == 0;
        self.batch.queued += 1;
        let command = match first {
            true => {
                self.status.bytes_mut().fill(0);
                let begun = self.commands.begin();
                begun.inspect_err(|_| self.batch.queued = 0)?
            }
            false => self.commands.buffer,
        };
        copy_in(device, command, scratch, places);
        for image in images.iter_mut() {
            image.before(device, command);
        }
        let point = vk::PipelineBindPoint::COMPUTE;
        let [x, y, z] = run.groups;
        // SAFETY: the command buffer is recording, and everything it names stays alive until
        // `settle` has waited for the device (the parts' sets and slots are freed only then).
        unsafe {
            device.cmd_bind_pipeline(command, point, pipeline);
            device.cmd_bind_descriptor_sets(command, point, layout, 0, &[set], &[]);
            device.cmd_dispatch(command, x, y, z);
        }
        for image in images.iter_mut() {
            image.after(command);
        }
        let stored = (run.ranges.iter()).zip(places).filter(|(it, _)| it.stored);
        let back: Vec<&Place> = stored.clone().map(|(_, place)| place).collect();
        copy_back(device, command, scratch, &back);
        between(device, command);
        let written = stored.map(|(it, _)| (it.address, it.bytes, None));
        self.queued_writes.extend(written);
        Ok(LaneRan {
            direct,
            copied,
            gpu: None,
        })
    }
}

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
