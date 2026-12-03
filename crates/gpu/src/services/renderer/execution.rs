use super::{DeviceRenderer, Draw, Error, Registers, Renderer, draw_log};
use crate::services::completion::Done;
use crate::services::flushes::Flush;
use os::GuestAccess;

impl Renderer for DeviceRenderer {
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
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
        crate::services::measured::draw(
            request,
            |it| self.device.record_overlapped(it),
            |it| pool.keep_request(it),
        )
    }

    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        self.device.finish(why)
    }

    fn send(&mut self, why: Flush) -> Result<Option<Done>, Error> {
        self.device.send(why)
    }
}
