use super::{DeviceRenderer, Dispatch, Draw, Error, Registers, Renderer, draw_log};
use crate::services::completion::Done;
use crate::services::flushes::Flush;
use os::GuestAccess;

impl Renderer for DeviceRenderer {
    /// Prepares the draw here and queues it for the recorder (`recorder.rs`).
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
        self.recorder.record(request)
    }

    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        self.recorder.finish(why)
    }

    fn send(&mut self, why: Flush) -> Result<Option<Done>, Error> {
        self.recorder.send(why)
    }

    /// GNM's compute dispatches (`compute.rs`).
    fn dispatch(
        &mut self,
        registers: &Registers,
        dispatch: &Dispatch,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        self.dispatch_compute(registers, dispatch, memory)
    }
}
