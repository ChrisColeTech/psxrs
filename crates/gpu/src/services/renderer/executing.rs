//! The device renderer as the PS4 executor uses it.

use std::sync::Arc;

use os::GuestAccess;

use super::{DeviceRenderer, draw_log};
use crate::model::{Draw, Error, Registers};
use crate::services::executor::{DrawsDone, Renderer};
use crate::services::flushes::Flush;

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
            |it| self.device.record(it),
            |it| pool.keep_request(it),
        )
    }

    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        self.device.finish(why)
    }

    /// The batch is submitted, and the next draws are recorded while it runs.
    fn send(&mut self, why: Flush) -> Result<(), Error> {
        self.device.send(why)
    }

    fn drawing(&self) -> Option<Arc<dyn DrawsDone>> {
        Some(self.device.drawing())
    }
}
