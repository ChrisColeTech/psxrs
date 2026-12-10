//! A packet's write of guest memory recorded after the wave-model dispatches put off
//! (`wave_batch.rs`): an end-of-shader label or a DMA copy, made by the queue once the shaders
//! before it end, as the console's command processor makes it, and seen by the dispatches
//! recorded after it.

use ash::vk;

use super::WaveRunner;
use super::batch::barrier;
use crate::model::Error;

impl WaveRunner {
    /// Records the 32-bit `value` written to guest memory at `address` once the dispatches put
    /// off have ended; false (nothing recorded) when none is, or no one import holds the word.
    pub fn label(&mut self, address: u64, value: u32) -> Result<bool, Error> {
        let found = self.memory.locate(address, 4);
        let Some((buffer, offset)) = found.filter(|_| self.batch.queued > 0) else {
            return Ok(false);
        };
        let command = self.transfer_after();
        let device = &self.context.device;
        // SAFETY: the command buffer is recording, outside a render pass; the buffer is live
        // until `settle` waits (pieces are freed only at a sync, which settles first), and the
        // word is 4-byte aligned inside it.
        unsafe { device.cmd_update_buffer(command, buffer, offset, &value.to_le_bytes()) };
        self.transfer_before(command);
        self.queued_writes.push((address, 4, Some(value)));
        Ok(true)
    }

    /// Records the copy of `bytes` of guest memory from `source` to `target` once the
    /// dispatches put off have ended; false (nothing recorded) as for `label`, or when the
    /// ranges overlap.
    pub fn copy(&mut self, source: u64, target: u64, bytes: u64) -> Result<bool, Error> {
        let apart = source + bytes <= target || target + bytes <= source;
        let from = self.memory.locate(source, bytes);
        let to = self.memory.locate(target, bytes);
        let (Some(from), Some(to), true) = (from, to, apart && self.batch.queued > 0) else {
            return Ok(false);
        };
        let command = self.transfer_after();
        let region = [vk::BufferCopy::default()
            .src_offset(from.1)
            .dst_offset(to.1)
            .size(bytes)];
        // SAFETY: as in `label`; both ranges are inside their buffers and don't overlap.
        unsafe { (self.context.device).cmd_copy_buffer(command, from.0, to.0, &region) };
        self.transfer_before(command);
        self.queued_writes.push((target, bytes, None));
        if crate::services::write_watch::watched().is_some() {
            let what = format!("a device DMA copy from {source:#x}");
            crate::services::write_watch::note(&what, target, bytes as usize);
        }
        Ok(true)
    }

    /// What the labels and copies queued so far leave in the dword at `address`: `None` when
    /// none writes it, `Some(None)` when a copy or a part of a label does.
    pub fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        let covers = |&&(at, bytes, _): &&(u64, u64, Option<u32>)| {
            address < at.saturating_add(bytes) && at < address.saturating_add(4)
        };
        let (at, _, value) = *self.queued_writes.iter().rfind(covers)?;
        Some(value.filter(|_| at == address))
    }

    /// Orders a transfer after the dispatches recorded so far.
    fn transfer_after(&self) -> vk::CommandBuffer {
        let command = self.commands.buffer;
        let stages = (
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::PipelineStageFlags::TRANSFER,
        );
        let access = vk::AccessFlags::TRANSFER_READ | vk::AccessFlags::TRANSFER_WRITE;
        let access = (vk::AccessFlags::SHADER_WRITE, access);
        barrier(&self.context.device, command, access, stages);
        command
    }

    /// Orders the dispatches recorded next after the transfer.
    fn transfer_before(&self, command: vk::CommandBuffer) {
        let stages = (
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::COMPUTE_SHADER,
        );
        let read = vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE;
        let access = (vk::AccessFlags::TRANSFER_WRITE, read);
        barrier(&self.context.device, command, access, stages);
    }
}
