//! The order of a queued GDS transfer (`platform/wave_gds.rs`) with the draws before it. The
//! transfer is recorded into the wave stream, which this thread submits; the draws are
//! submitted by the recorder's thread. A draw that binds the Global Data Share (an append or
//! a consume) must reach the queue before the transfer, as it comes before it on the console:
//! the draws so far are sent, and the recorder is waited for until it has submitted them. The
//! device is not waited for. Draws that don't bind the GDS need no order with it.

use super::{DeviceRenderer, Error};
use crate::services::executor::QueuedWrite;
use crate::services::flushes::Flush;

impl DeviceRenderer {
    /// Before `write` is recorded: when it is a GDS transfer and a draw queued since the
    /// last one binds the GDS, the draws so far are submitted first.
    pub(super) fn before_queued(&mut self, write: &QueuedWrite) -> Result<(), Error> {
        if !matches!(write, QueuedWrite::Gds(_)) || !self.gds_draws {
            return Ok(());
        }
        self.gds_draws = false;
        self.recorder.send(Flush::Wait)?;
        drop(self.recorder.device()?);
        Ok(())
    }
}
