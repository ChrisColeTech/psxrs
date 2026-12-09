use super::{DeviceRenderer, Dispatch, Draw, Error, Registers, Renderer, draw_log};
use crate::services::completion::Done;
use crate::services::flushes::Flush;
use os::GuestAccess;

impl Renderer for DeviceRenderer {
    /// Prepares the draw here and queues it for the recorder (`recorder.rs`). A draw whose
    /// pixel program stores texels to an image is drawn alone and its image written back to
    /// guest memory before anything else reads it (`docs/waves/M7.md` §20).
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
        if request.stored_images().next().is_some() {
            let backs = self.recorder.record_stored(request)?;
            for (texture, levels) in backs {
                super::compute_wave_images::write_levels(memory, &texture, &levels)?;
            }
            self.pool.forget_textures();
            self.watch.check(memory, "a stored draw's write-back");
            return Ok(());
        }
        self.watch.check(memory, "a draw");
        self.recorder.record(request)
    }

    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        // A batch's end is a CPU-visible point: no texture read of the next one is the same.
        self.pool.forget_textures();
        self.recorder.finish(why)
    }

    fn send(&mut self, why: Flush) -> Result<Option<Done>, Error> {
        self.pool.forget_textures();
        self.recorder.send(why)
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
        self.recorder.finish(Flush::Wait)?;
        self.compute.gds_write(offset, bytes)
    }

    /// A packet that consumes the GDS: every draw before it is done, then the bytes the shaders
    /// left are read back from the device's one buffer.
    fn gds_read(&mut self, offset: u64, bytes: &mut [u8]) -> Result<(), Error> {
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
