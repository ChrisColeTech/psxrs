use super::{DeviceRenderer, Dispatch, Draw, Error, Registers, Renderer, draw_log};
use crate::services::completion::Done;
use crate::services::executor::QueuedWrite;
use crate::services::flushes::Flush;
use os::GuestAccess;

impl Renderer for DeviceRenderer {
    /// Works out the draw's shell here and hands it to the binding thread, which reads its
    /// memory and queues it for the recorder (`binds.rs`, `docs/waves/FLWIN-BIND.md`). A draw
    /// whose program stores to an image is made here (`stored`).
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let Some(shell) = self.shell(registers, draw, memory)? else {
            draw_log::log(None);
            return Ok(());
        };
        self.gds_draws |= shell.gds.is_some();
        self.watch.check(memory, "a draw");
        // A developer's record of this draw (`PSXRS_DIAG_DRAW_RECORD`) is made here, before
        // it is queued.
        let record = super::draw_record::wanted(&shell.request);
        if record.is_some() || shell.stores() || self.binds.inline() {
            let record = record.map(|index| (index, registers, draw));
            return self.made_here(shell, memory, record);
        }
        self.binds.hand_off(shell, memory)
    }

    /// The wave-model dispatches put off (`platform/wave_stream.rs`) are sent, not waited for:
    /// the queue orders what comes after them, and the host's reads wait for them only where
    /// they may write (`device_writes`). No draw is handed off while a run is open: a dispatch
    /// waits for the draws before it, and this comes before the draws after it.
    /// An image dispatch made later (`compute_wave_later.rs`) is not waited for here: what
    /// comes after it reaches the device behind it through the binding stage and the recorder.
    fn dispatches_done(&mut self) -> Result<(), Error> {
        self.compute.send()
    }

    fn device_writes(&self) -> Option<std::sync::Arc<dyn crate::services::executor::DeviceWrites>> {
        let flight: std::sync::Arc<dyn crate::services::executor::DeviceWrites> =
            self.compute.flight.clone();
        Some(flight)
    }

    fn after_dispatches(&mut self, write: QueuedWrite) -> Result<bool, Error> {
        self.binds.drain("a queued write")?;
        self.images_recorded()?;
        self.before_queued(&write)?;
        self.compute.after(write)
    }

    fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        self.compute.queued_word(address)
    }

    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        self.images_recorded()?;
        let mut state = self.binds.now("a finish")?;
        crate::services::platform::because("batch finish");
        self.compute.settle()?;
        // A batch's end is a CPU-visible point: no texture read of the next one is the same.
        state.pool.forget_textures();
        state.live.clear();
        drop(state);
        self.gds_draws = false;
        self.recorder.finish(why)
    }

    /// A packet is about to write guest memory at `written`: the draws that read it there when
    /// they run go first, as they come first on the console (`live_reads.rs`).
    fn guest_writing(&mut self, written: Option<(u64, u64)>) -> Result<(), Error> {
        self.finish_live_reads(written)
    }

    fn send(&mut self, why: Flush) -> Result<Option<Done>, Error> {
        let mut state = self.binds.now("a send")?;
        state.pool.forget_textures();
        state.pool.streams.sent();
        state.pool.buffers.sent();
        drop(state);
        self.recorder.send(why)
    }

    /// The buffer's dispatches and draws are sent, not waited for. Draws that read guest memory
    /// live stay marked: a later packet's write still waits for them.
    fn end_buffer(&mut self) -> Result<(), Error> {
        self.binds.drain("a buffer's end")?;
        self.compute.send()?;
        self.send(Flush::BufferEnd).map(|_| ())
    }

    /// The executor wrote guest memory: a texture read before from the bytes it wrote is stale.
    /// The draws before the write were made first (`reads_done`); a refusal among them stays
    /// for the next call to answer.
    fn guest_wrote(&mut self, written: Option<(u64, u64)>) {
        // A transfer into registers or the GDS wrote no guest memory: nothing to wait for.
        if written.is_some_and(|(_, bytes)| bytes == 0) {
            return;
        }
        if let Ok(mut state) = self.binds.now("a guest write") {
            match written {
                Some(written) => state.pool.forget_textures_in(written),
                None => state.pool.forget_textures(),
            }
        }
    }

    /// A DMA packet's write to the Global Data Share: every draw before it is done (so nothing
    /// is using the host mapping), then the bytes go into the one device GDS.
    fn gds_write(&mut self, offset: u64, bytes: &[u8]) -> Result<(), Error> {
        self.images_recorded()?;
        self.binds.now("a GDS transfer")?.live.clear();
        crate::services::platform::because("gds");
        self.compute.settle()?;
        self.recorder.finish(Flush::Wait)?;
        self.compute.gds_write(offset, bytes)
    }

    /// A packet that consumes the GDS: every draw before it is done, then the bytes the shaders
    /// left are read back from the device's one buffer.
    fn gds_read(&mut self, offset: u64, bytes: &mut [u8]) -> Result<(), Error> {
        self.images_recorded()?;
        self.binds.now("a GDS transfer")?.live.clear();
        crate::services::platform::because("gds");
        self.compute.settle()?;
        self.recorder.finish(Flush::Wait)?;
        self.compute.gds_read(offset, bytes)
    }

    /// GNM's compute dispatches (`compute.rs`), once the draws before them have read their
    /// memory (`binds.now` there): a dispatch's run may write it. An image dispatch that
    /// writes none is made later, behind them (`compute_wave_later.rs`).
    fn dispatch(
        &mut self,
        registers: &Registers,
        dispatch: &Dispatch,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        // A dispatch may write guest memory, on the device or after it ends: the draws that
        // read it live where it stores go to the queue first (`LiveReads::before_dispatch`,
        // asked once its stores are known), and each submission waits there for the one
        // before it (`platform/queue.rs`), so the device runs them first.
        let ran = self.dispatch_compute(registers, dispatch, memory);
        // A dispatch may write guest memory back (`compute_wave_written.rs`); a wave-model run
        // with no memory write and no stored image leaves every texture read good.
        if (ran.is_err() || self.compute.wrote)
            && let Ok(mut state) = self.binds.now("a dispatch")
        {
            state.pool.forget_textures();
        }
        self.watch.check(memory, "a compute dispatch");
        ran
    }

    fn reads_done(&mut self, why: &'static str) -> Result<(), Error> {
        self.binds.drain(why)
    }
}

#[path = "execution_here.rs"]
mod here;

// Here, not beside `StageRequest::writes_back`: `tests/services` compiles `request.rs` without
// the renderer the test builds its stages with.
#[cfg(test)]
#[path = "tests/stored_request.rs"]
mod writes_back;
