//! The wave-model dispatches that `wave_run.rs` puts off into one command buffer: each one's
//! params in its own slot of a ring, bound at a dynamic offset, and a barrier after each so the
//! next sees the memory it wrote, as dispatches in one queue do on the console. A dispatch's
//! submit and wait cost ~1.3 ms whatever its size (`docs/waves/M7.md` §27.3), so a run of small
//! dispatches is sent and waited for once. An end-of-shader label or a DMA copy after them is
//! made by the queue in order (`wave_queued.rs`).

use std::sync::Arc;
use std::time::Duration;

use ash::vk;
use shader::wave_layout::{PARAM_WORDS, PARAMS_BINDING};

use super::super::context::Context;
use super::super::resources::HostBuffer;
use super::super::wave_status::{status_flags, written_pages};
use super::{WaveDispatch, WaveRunner};
use crate::model::Error;

/// The most dispatches one command buffer holds.
const SLOTS: u64 = 256;
pub(super) const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
/// The params binding: one window of the ring, moved by each dispatch's dynamic offset.
pub(super) const PARAMS: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER_DYNAMIC;

/// What a pipeline's set was last written with: the page table, its bytes and the GDS.
pub(super) type Described = (vk::Buffer, u64, Option<vk::Buffer>);

pub(super) struct Batch {
    pub ring: HostBuffer,
    stride: u64,
    /// Dispatches recorded and not yet submitted.
    pub queued: u64,
    /// A wave-model dispatch is among them: what it writes isn't known until the settle.
    pub unlisted: bool,
}

impl Batch {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        let align = (context.properties.limits).min_storage_buffer_offset_alignment;
        let align = align.max(1);
        let stride = (u64::from(PARAM_WORDS) * 4).div_ceil(align) * align;
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let ring = HostBuffer::create(context, stride * SLOTS, usage)?;
        Ok(Self {
            ring,
            stride,
            queued: 0,
            unlisted: false,
        })
    }

    pub fn full(&self) -> bool {
        self.queued >= SLOTS
    }

    /// Writes the params into the next slot and answers its offset.
    pub fn place(&mut self, params: &[u32]) -> Result<u32, Error> {
        let at = self.queued * self.stride;
        let offset = u32::try_from(at).map_err(|_| Error::Driver("a params slot".into()))?;
        let range = at as usize..(at + self.stride) as usize;
        let slot = self.ring.bytes_mut().get_mut(range);
        let slot = slot.ok_or_else(|| Error::Driver("the params ring is full".into()))?;
        slot.fill(0);
        for (at, word) in params.iter().take(PARAM_WORDS as usize).enumerate() {
            slot[at * 4..at * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        self.queued += 1;
        self.unlisted = true;
        Ok(offset)
    }
}

impl WaveRunner {
    pub(super) fn fits(&self, run: &WaveDispatch<'_>) -> Result<(), Error> {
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

    /// Submits the dispatches put off, waits for them, and refuses by name a flag one of them
    /// set; answers the device's time for them, when it was measured. Its wait and that time go
    /// to the batch times (`Flush::WaveDispatches`).
    pub fn settle(&mut self) -> Result<Option<Duration>, Error> {
        if self.batch.queued == 0 {
            return Ok(None);
        }
        let started = std::time::Instant::now();
        let span = crate::services::measured::Span::WaveSettles;
        let gpu = crate::services::measured::spent(span, || self.settle_now())?;
        let timing = crate::services::batch_times::Timing {
            gpu,
            waited: started.elapsed(),
        };
        crate::services::batch_times::add(crate::services::flushes::Flush::WaveDispatches, timing);
        Ok(gpu)
    }

    fn settle_now(&mut self) -> Result<Option<Duration>, Error> {
        let queued = std::mem::take(&mut self.batch.queued);
        if queued == 0 {
            return Ok(None);
        }
        let access = vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::TRANSFER_WRITE;
        let stages = vk::PipelineStageFlags::COMPUTE_SHADER | vk::PipelineStageFlags::TRANSFER;
        let to_host = (access, vk::AccessFlags::HOST_READ);
        let command = self.commands.buffer;
        barrier(
            &self.context.device,
            command,
            to_host,
            (stages, vk::PipelineStageFlags::HOST),
        );
        let sent = self.commands.submit(None, None);
        let timing = self.commands.take_timing();
        sent?;
        self.batch.unlisted = false;
        (self.lane.as_mut()).map_or(Ok(()), super::lane_parts::LaneParts::reset)?;
        // What the device wrote, for the write watch: the logged pages (every imported range
        // when the log overflowed), and the labels' and copies' ranges.
        let mut written =
            written_pages(self.status.bytes()).unwrap_or_else(|| self.memory.ranges());
        written.extend(
            self.queued_writes
                .drain(..)
                .map(|(at, bytes, _)| (at, bytes)),
        );
        os::watch::device_wrote(&written);
        status_flags(self.status.bytes()).map_err(|error| match queued {
            1 => error,
            _ => Error::Unsupported(format!("one of {queued} dispatches run together: {error}")),
        })?;
        Ok(timing.and_then(|it| it.gpu))
    }
}

/// Writes the set's buffers, each whole but the params ring's, which is one slot's window.
pub(super) fn write_buffers(
    device: &ash::Device,
    set: vk::DescriptorSet,
    buffers: &[(u32, vk::Buffer, u64)],
) {
    for &(binding, buffer, bytes) in buffers {
        let (kind, bytes) = match binding == PARAMS_BINDING {
            true => (PARAMS, u64::from(PARAM_WORDS) * 4),
            false => (STORAGE, bytes),
        };
        let info = [vk::DescriptorBufferInfo::default()
            .buffer(buffer)
            .offset(0)
            .range(bytes)];
        let write = [vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(binding)
            .descriptor_type(kind)
            .buffer_info(&info)];
        // SAFETY: the set and the buffer are live, and no recorded or submitted work uses the
        // set: a set is written again only with no dispatch put off (`wave_run.rs`).
        unsafe { device.update_descriptor_sets(&write, &[]) };
    }
}

/// After each dispatch: the next one's reads and writes see what it wrote.
pub(super) fn between(device: &ash::Device, command: vk::CommandBuffer) {
    let access = vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE;
    let stage = vk::PipelineStageFlags::COMPUTE_SHADER;
    barrier(
        device,
        command,
        (vk::AccessFlags::SHADER_WRITE, access),
        (stage, stage),
    );
}

pub(super) fn barrier(
    device: &ash::Device,
    command: vk::CommandBuffer,
    (from, to): (vk::AccessFlags, vk::AccessFlags),
    (after, before): (vk::PipelineStageFlags, vk::PipelineStageFlags),
) {
    let memory = [vk::MemoryBarrier::default()
        .src_access_mask(from)
        .dst_access_mask(to)];
    let flags = vk::DependencyFlags::empty();
    // SAFETY: the command buffer is recording.
    unsafe { device.cmd_pipeline_barrier(command, after, before, flags, &memory, &[], &[]) };
}
