//! A wave run's submission (`wave_stream.rs`): after the draws it follows are on the queue
//! (FLWIN-REF R4, `WaveFlight::submit_after`), with the barriers that order it with every
//! submission before and after it, and no wait.

use super::WaveStream;
use crate::model::Error;

impl WaveStream {
    /// Submits the open run, if it recorded anything, and waits for nothing.
    pub fn send(&mut self) -> Result<(), Error> {
        let begun = self.open.as_ref().is_some_and(|(_, begun)| *begun);
        super::super::wave_flight::follow(&mut self.after, begun)?;
        let Some((mut run, begun)) = self.open.take() else {
            return Ok(());
        };
        if !begun {
            self.open = Some((run, false));
            return Ok(());
        }
        // Every submission after it in the queue, a draw batch's too, sees what it wrote.
        let device = &self.context.device;
        super::super::wave_run::stream_barrier(device, run.commands.buffer);
        super::super::wave_run::to_host(device, run.commands.buffer);
        self.queued = 0;
        let sent = run.commands.send(None, None);
        self.sent.push(run);
        self.last = Some(sent?);
        Ok(())
    }
}
