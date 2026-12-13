//! A DMA packet's transfer into or out of the Global Data Share made by the queue, in order
//! with the dispatches and the draws sent before it and with no wait on the host
//! (docs/waves/FPS-FL.md step 2): the packet's word filled into the GDS's buffer, guest
//! memory copied into it, or its bytes copied into the imported guest memory, recorded into
//! the stream's open run as a label or a copy is (`wave_queued.rs`). The console's command
//! processor makes the transfer when it reaches the packet, after the shaders before it; the
//! host used to wait for the whole device to make it itself.
//! reference-matched: shadPS4 `liverpool.cpp:652-687` makes these transfers device copies
//! (`InlineData`, `CopyBuffer` with the GDS flag) in the order of the command stream.

use ash::vk;

use super::WaveRunner;
use super::queued::{transfer_after, transfer_before};
use crate::model::Error;
use crate::services::executor::GdsWrite;

impl WaveRunner {
    /// Records `write` on the GDS's buffer `gds` after everything sent so far, and after the
    /// open run's dispatches; false (nothing recorded) when the device can't make it: a fill
    /// off the dword, guest memory no one import holds, or no stream made yet. A host read of
    /// a copy's target, and a host write of a copy's source, wait for it (`WaveFlight`).
    pub fn gds(&mut self, gds: vk::Buffer, write: GdsWrite) -> Result<bool, Error> {
        match write {
            GdsWrite::In {
                source: at, bytes, ..
            }
            | GdsWrite::Out {
                target: at, bytes, ..
            } => {
                self.memory.reach(at, bytes)?;
            }
            GdsWrite::Fill { .. } => {}
        }
        let located = match write {
            GdsWrite::Fill { offset, bytes, .. } => {
                let dwords = offset.is_multiple_of(4) && bytes.is_multiple_of(4);
                dwords.then_some(None)
            }
            GdsWrite::In { source, bytes, .. } => self.memory.locate(source, bytes).map(Some),
            GdsWrite::Out { target, bytes, .. } => self.memory.locate(target, bytes).map(Some),
        };
        let Some(located) = located else {
            return Ok(false);
        };
        let mut held = self.flight.lock();
        let Some(stream) = held.as_mut() else {
            return Ok(false);
        };
        let command = stream.command()?;
        let device = &self.context.device;
        transfer_after(device, command);
        let copy = |from: u64, to: u64, bytes: u64| {
            [vk::BufferCopy::default()
                .src_offset(from)
                .dst_offset(to)
                .size(bytes)]
        };
        match (write, located) {
            (
                GdsWrite::Fill {
                    offset,
                    word,
                    bytes,
                },
                _,
            ) => {
                // SAFETY: the command buffer is recording, outside a render pass; the GDS's
                // buffer is kept for the device's life and the executor checked the range is
                // inside it; the offset and the count are multiples of 4.
                unsafe { device.cmd_fill_buffer(command, gds, offset, bytes, word) };
            }
            (
                GdsWrite::In {
                    source,
                    offset,
                    bytes,
                },
                Some((import, at)),
            ) => {
                // SAFETY: as above; the import is live until the run retires, the ranges are
                // inside their buffers, and those are two buffers.
                unsafe { device.cmd_copy_buffer(command, import, gds, &copy(at, offset, bytes)) };
                stream.used_import(import, source, bytes);
                stream.writes.read(Some((source, bytes)));
            }
            (
                GdsWrite::Out {
                    offset,
                    target,
                    bytes,
                },
                Some((import, at)),
            ) => {
                // SAFETY: as for a copy in.
                unsafe { device.cmd_copy_buffer(command, gds, import, &copy(offset, at, bytes)) };
                stream.used_import(import, target, bytes);
                stream.writes.queue(target, bytes, None);
                if crate::services::write_watch::watched().is_some() {
                    let what = format!("a device DMA copy from GDS {offset:#x}");
                    crate::services::write_watch::note(&what, target, bytes as usize);
                }
            }
            (GdsWrite::In { .. } | GdsWrite::Out { .. }, None) => {}
        }
        transfer_before(device, command);
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/wave_gds.rs"]
mod tests;
