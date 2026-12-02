//! The end-of-pipe packet, whose write waits for its draws without the stream waiting, and
//! the memory every run sees through the writes still queued (`deferred.rs`).

use std::sync::Arc;

use os::{GraphicsEvent, GuestAccess};

use super::deferred::Ordered;
use super::{Executor, Renderer, memory};
use crate::constants::opcodes::END_OF_PIPE_EVENT;
use crate::model::Error;
use crate::services::flushes::Flush;

impl Executor {
    /// The guest memory a run uses, ordered after the queued writes, with the renderer's
    /// draws to wait for.
    pub(super) fn ordered<'a>(
        &self,
        memory: &'a dyn GuestAccess,
        renderer: &dyn Renderer,
    ) -> Result<Ordered<'a>, Error> {
        let deferred = Arc::clone(&self.deferred);
        deferred
            .draws_with(renderer.drawing())
            .map_err(Error::Driver)?;
        Ok(Ordered { memory, deferred })
    }

    /// `IT_EVENT_WRITE_EOP`: the draws before it are sent, and its write is queued until
    /// they are done. Its interrupt is raised with the run's others, once the run has ended.
    pub(super) fn end_of_pipe(
        &mut self,
        body: &[u32],
        memory: &dyn GuestAccess,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        let stop = |reason: String| Error::command(0, reason);
        let (write, raises) = memory::end_of_pipe(body).map_err(stop)?;
        renderer.send(Flush::EndOfPipe)?;
        if let Some(write) = write {
            self.deferred.push(write, memory).map_err(stop)?;
        }
        if raises {
            let ident = END_OF_PIPE_EVENT;
            self.events.push(GraphicsEvent::EndOfPipe { ident });
        }
        Ok(())
    }
}
