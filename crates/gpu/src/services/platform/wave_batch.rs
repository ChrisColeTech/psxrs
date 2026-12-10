//! What a wave-model run's command buffer records besides its dispatches (`wave_stream.rs`):
//! each dispatch's params come from its slot of the ring, bound at a dynamic offset; a barrier
//! after each lets the next see the memory it wrote, as dispatches in one queue do on the
//! console; a run opens with a barrier from every earlier submission in the queue and closes
//! with one to the host. A dispatch's submit and wait cost ~1.3 ms whatever its size
//! (`docs/waves/M7.md` §27.3), so dispatches go together, and since W3 no run is waited for
//! until something reads what it wrote (`wave_flight.rs`).

use ash::vk;
use shader::wave_layout::{PARAM_WORDS, PARAMS_BINDING};

use super::WaveDispatch;
use super::WaveRunner;
use crate::model::Error;

pub(super) const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
/// The params binding: one window of the ring, moved by each dispatch's dynamic offset.
pub(super) const PARAMS: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER_DYNAMIC;

/// What a pipeline's set was last written with: the page table, its bytes and the GDS.
pub(super) type Described = (vk::Buffer, u64, Option<vk::Buffer>);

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
        // set: a set is written again only with every run retired (`wave_run.rs`).
        unsafe { device.update_descriptor_sets(&write, &[]) };
    }
}

/// Writes the set's samplers by binding.
pub(super) fn write_samplers(
    device: &ash::Device,
    set: vk::DescriptorSet,
    samplers: &[(u32, vk::Sampler)],
) {
    for &(binding, handle) in samplers {
        let info = [vk::DescriptorImageInfo::default().sampler(handle)];
        let write = [vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(binding)
            .descriptor_type(vk::DescriptorType::SAMPLER)
            .image_info(&info)];
        // SAFETY: the set and the sampler are live, and no recorded work uses the set: a
        // dispatch with images runs alone, after every run has retired.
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

/// At a run's start: every earlier submission's writes are seen by this run.
pub(in crate::services::platform) fn stream_barrier(
    device: &ash::Device,
    command: vk::CommandBuffer,
) {
    let all = vk::PipelineStageFlags::ALL_COMMANDS;
    let access = vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE;
    barrier(
        device,
        command,
        (vk::AccessFlags::MEMORY_WRITE, access),
        (all, all),
    );
}

/// At a run's end: what its dispatches and transfers wrote is made visible to the host.
pub(in crate::services::platform) fn to_host(device: &ash::Device, command: vk::CommandBuffer) {
    let access = vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::TRANSFER_WRITE;
    let stages = vk::PipelineStageFlags::COMPUTE_SHADER | vk::PipelineStageFlags::TRANSFER;
    barrier(
        device,
        command,
        (access, vk::AccessFlags::HOST_READ),
        (stages, vk::PipelineStageFlags::HOST),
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
