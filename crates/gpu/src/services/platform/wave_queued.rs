//! A packet's write of guest memory recorded after the wave-model runs in flight
//! (`wave_stream.rs`): an end-of-shader label or a DMA copy, made by the queue once the shaders
//! before it end, as the console's command processor makes it, and seen by the dispatches
//! recorded after it. The guest sees a label once the work before it is done, with no wait on
//! the host (docs/waves/W3.md §3).

use ash::vk;

use super::WaveRunner;
use super::batch::barrier;
use crate::model::Error;

impl WaveRunner {
    /// Sends the open run, waiting for nothing.
    pub fn send(&mut self) -> Result<(), Error> {
        if super::super::release::enabled() {
            super::super::release::locate(|at, bytes| {
                self.memory.locate(at, bytes).map(|(_, offset)| offset)
            });
        }
        self.flight.send()
    }

    /// Holds `keep` until the runs in flight have been waited for (`WaveStream::retain`).
    pub fn retain(&mut self, keep: impl Send + 'static) {
        let mut held = self.flight.lock();
        if let Some(stream) = held.as_mut() {
            stream.retain(Box::new(keep));
        }
    }

    /// Waits for every run sent (`WaveStream::retire`); answers the device's time for them.
    pub fn settle(&mut self) -> Result<Option<std::time::Duration>, Error> {
        self.flight.retire()
    }

    /// Records the 32-bit `value` written to guest memory at `address` once the runs in flight
    /// have ended; false (nothing recorded) when no dispatch is open or sent (a draw or
    /// another packet came between: the executor lands it in order), or no one import holds
    /// the word. A dispatch already submitted is followed by recording this into the next run.
    pub fn label(&mut self, address: u64, value: u32) -> Result<bool, Error> {
        self.word(address, value, false)
    }

    /// As `label`, ahead of a dispatch about to be recorded that reads the word: recorded
    /// with no dispatch open or sent too, at the head of the run the dispatch goes into.
    pub fn label_ahead(&mut self, address: u64, value: u32) -> Result<bool, Error> {
        self.word(address, value, true)
    }

    fn word(&mut self, address: u64, value: u32, ahead: bool) -> Result<bool, Error> {
        self.memory.reach(address, 4)?;
        let Some((buffer, offset)) = self.memory.locate(address, 4) else {
            return Ok(false);
        };
        let mut held = self.flight.lock();
        let Some(stream) = held.as_mut().filter(|it| ahead || it.follows()) else {
            return Ok(false);
        };
        let command = stream.command()?;
        let device = &self.context.device;
        transfer_after(device, command);
        // SAFETY: the command buffer is recording, outside a render pass; the buffer is live
        // until the run retires (pieces are freed only after a retirement), and the word is
        // 4-byte aligned inside it.
        unsafe { device.cmd_update_buffer(command, buffer, offset, &value.to_le_bytes()) };
        stream.used_import(buffer, address, 4);
        transfer_before(device, command);
        stream.writes.queue(address, 4, Some(value));
        Ok(true)
    }

    /// Records the copy of `bytes` of guest memory from `source` to `target` once the runs in
    /// flight have ended; false (nothing recorded) as for `label`, or when the ranges overlap.
    /// A dispatch already submitted is followed the same way `label` follows one.
    pub fn copy(&mut self, source: u64, target: u64, bytes: u64) -> Result<bool, Error> {
        let apart = source + bytes <= target || target + bytes <= source;
        self.memory.reach(source, bytes)?;
        self.memory.reach(target, bytes)?;
        let from = self.memory.locate(source, bytes);
        let to = self.memory.locate(target, bytes);
        let (Some(from), Some(to), true) = (from, to, apart) else {
            return Ok(false);
        };
        let mut held = self.flight.lock();
        let Some(stream) = held.as_mut().filter(|stream| stream.follows()) else {
            return Ok(false);
        };
        let command = stream.command()?;
        let device = &self.context.device;
        transfer_after(device, command);
        let region = [vk::BufferCopy::default()
            .src_offset(from.1)
            .dst_offset(to.1)
            .size(bytes)];
        // SAFETY: as in `label`; both ranges are inside their buffers and don't overlap.
        unsafe { device.cmd_copy_buffer(command, from.0, to.0, &region) };
        stream.used_import(from.0, source, bytes);
        stream.used_import(to.0, target, bytes);
        transfer_before(device, command);
        stream.writes.queue(target, bytes, None);
        stream.writes.read(Some((source, bytes)));
        if crate::services::write_watch::watched().is_some() {
            let what = format!("a device DMA copy from {source:#x}");
            crate::services::write_watch::note(&what, target, bytes as usize);
        }
        Ok(true)
    }

    /// What the labels and copies queued so far leave in the dword at `address`: `None` when
    /// none writes it, `Some(None)` when a copy or a part of a label does.
    pub fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        self.flight.queued_word(address)
    }
}

/// Orders a transfer after the dispatches recorded so far.
pub(super) fn transfer_after(device: &ash::Device, command: vk::CommandBuffer) {
    let stages = (
        vk::PipelineStageFlags::COMPUTE_SHADER,
        vk::PipelineStageFlags::TRANSFER,
    );
    let access = vk::AccessFlags::TRANSFER_READ | vk::AccessFlags::TRANSFER_WRITE;
    barrier(
        device,
        command,
        (vk::AccessFlags::SHADER_WRITE, access),
        stages,
    );
}

/// Orders the dispatches recorded next after the transfer.
pub(super) fn transfer_before(device: &ash::Device, command: vk::CommandBuffer) {
    let stages = (
        vk::PipelineStageFlags::TRANSFER,
        vk::PipelineStageFlags::COMPUTE_SHADER,
    );
    let read = vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE;
    barrier(
        device,
        command,
        (vk::AccessFlags::TRANSFER_WRITE, read),
        stages,
    );
}
