use super::{DeviceRenderer, Dispatch, Draw, Error, Registers, Renderer, draw_log};
use crate::services::completion::Done;
use crate::services::executor::QueuedWrite;
use crate::services::flushes::Flush;
use os::GuestAccess;

impl Renderer for DeviceRenderer {
    /// Prepares the draw here and queues it for the recorder (`recorder.rs`). A draw whose
    /// pixel program stores texels to an image in guest memory is drawn alone and its image
    /// written back before anything else reads it (`docs/waves/M7.md` §20); one that stores
    /// only to render targets is queued like any other (`docs/waves/FLWIN-BACK.md`).
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        for recorded in self.recorder.returned() {
            self.pool.keep_request(recorded);
        }
        let request = self.request(registers, draw, memory)?;
        draw_log::log(request.as_ref());
        let Some(request) = request else {
            return Ok(());
        };
        let (pairs, pool) = (&mut self.float_pairs, &mut self.pool);
        if let Err(error) = pairs.check(&request, registers, &mut self.modules, memory) {
            pool.keep_request(request);
            return Err(error);
        }
        super::dispatch_trace::drew();
        self.gds_draws |= super::gds_order::uses_gds(&request);
        // A store to a render target goes to the device's image there and writes nothing back
        // (`bound_texture::stored_image`): such a draw is recorded with the batch, as any draw
        // is; the batch's barriers order it against the target's other uses. Only a store to
        // guest memory is drawn alone and written back.
        if request.writes_back() {
            let backs = self.recorder.record_stored(request)?;
            for (texture, levels) in backs {
                super::compute_wave_images::write_levels(memory, &texture, &levels)?;
            }
            self.pool.forget_textures();
            self.watch.check(memory, "a stored draw's write-back");
            return Ok(());
        }
        self.watch.check(memory, "a draw");
        self.live.note(&request);
        self.recorder.record(request)
    }

    /// The wave-model dispatches put off (`platform/wave_stream.rs`) are sent, not waited for:
    /// the queue orders what comes after them, and the host's reads wait for them only where
    /// they may write (`device_writes`).
    fn dispatches_done(&mut self) -> Result<(), Error> {
        self.compute.send()
    }

    fn device_writes(&self) -> Option<std::sync::Arc<dyn crate::services::executor::DeviceWrites>> {
        let flight: std::sync::Arc<dyn crate::services::executor::DeviceWrites> =
            self.compute.flight.clone();
        Some(flight)
    }

    fn after_dispatches(&mut self, write: QueuedWrite) -> Result<bool, Error> {
        self.before_queued(&write)?;
        self.compute.after(write)
    }

    fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        self.compute.queued_word(address)
    }

    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        crate::services::platform::because("batch finish");
        self.compute.settle()?;
        // A batch's end is a CPU-visible point: no texture read of the next one is the same.
        self.pool.forget_textures();
        self.live.clear();
        self.gds_draws = false;
        self.recorder.finish(why)
    }

    /// A packet is about to write guest memory at `written`: the draws that read it there when
    /// they run go first, as they come first on the console (`live_reads.rs`).
    fn guest_writing(&mut self, written: Option<(u64, u64)>) -> Result<(), Error> {
        self.finish_live_reads(written)
    }

    fn send(&mut self, why: Flush) -> Result<Option<Done>, Error> {
        self.pool.forget_textures();
        self.pool.streams.sent();
        self.recorder.send(why)
    }

    /// The buffer's dispatches and draws are sent, not waited for. Draws that read guest memory
    /// live stay marked: a later packet's write still waits for them.
    fn end_buffer(&mut self) -> Result<(), Error> {
        self.compute.send()?;
        self.send(Flush::BufferEnd).map(|_| ())
    }

    /// The executor wrote guest memory: a texture read before from the bytes it wrote is stale.
    fn guest_wrote(&mut self, written: Option<(u64, u64)>) {
        match written {
            Some(written) => self.pool.forget_textures_in(written),
            None => self.pool.forget_textures(),
        }
    }

    /// A DMA packet's write to the Global Data Share: every draw before it is done (so nothing
    /// is using the host mapping), then the bytes go into the one device GDS.
    fn gds_write(&mut self, offset: u64, bytes: &[u8]) -> Result<(), Error> {
        self.live.clear();
        crate::services::platform::because("gds");
        self.compute.settle()?;
        self.recorder.finish(Flush::Wait)?;
        self.compute.gds_write(offset, bytes)
    }

    /// A packet that consumes the GDS: every draw before it is done, then the bytes the shaders
    /// left are read back from the device's one buffer.
    fn gds_read(&mut self, offset: u64, bytes: &mut [u8]) -> Result<(), Error> {
        self.live.clear();
        crate::services::platform::because("gds");
        self.compute.settle()?;
        self.recorder.finish(Flush::Wait)?;
        self.compute.gds_read(offset, bytes)
    }

    /// GNM's compute dispatches (`compute.rs`).
    fn dispatch(
        &mut self,
        registers: &Registers,
        dispatch: &Dispatch,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        // A dispatch may write any guest memory, on the device or after it ends: the draws that
        // read it live go to the queue first, and each submission waits there for the one
        // before it (`platform/queue.rs`), so the device runs them first.
        self.send_live_reads()?;
        let ran = self.dispatch_compute(registers, dispatch, memory);
        // A dispatch may write guest memory back (`compute_wave_written.rs`); a wave-model run
        // with no memory write and no stored image leaves every texture read good.
        if ran.is_err() || self.compute.wrote {
            self.pool.forget_textures();
        }
        self.watch.check(memory, "a compute dispatch");
        ran
    }
}

impl DeviceRenderer {
    /// Finishes the draws so far when one of them reads guest memory at `written` as it runs.
    fn finish_live_reads(&mut self, written: Option<(u64, u64)>) -> Result<(), Error> {
        if !self.live.read_at(written) {
            return Ok(());
        }
        self.live.clear();
        self.recorder.finish(Flush::LiveRead)
    }

    /// Sends the draws so far when one reads guest memory live, and waits only until the
    /// recording thread has submitted them, not for the device. They stay marked: a later
    /// write by the host still waits for them (`guest_writing`).
    fn send_live_reads(&mut self) -> Result<(), Error> {
        if !self.live.unsent() {
            return Ok(());
        }
        self.recorder.send(Flush::LiveRead)?;
        drop(self.recorder.device()?);
        Ok(())
    }
}

// Here, not beside `StageRequest::writes_back`: `tests/services` compiles `request.rs` without
// the renderer the test builds its stages with.
#[cfg(test)]
#[path = "tests/stored_request.rs"]
mod writes_back;
