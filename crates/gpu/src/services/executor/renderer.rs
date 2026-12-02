//! What the executor hands its draws to, and when it needs them done.

use std::sync::Arc;

use os::GuestAccess;

use super::deferred::Ordered;
use crate::constants::opcodes::{EVENT_WRITE_END_OF_SHADER, WAIT_REGISTER_OR_MEMORY};
use crate::model::{Draw, Error, Registers};
pub use crate::services::draws_done::DrawsDone;
use crate::services::flushes::Flush;

/// What turns a draw into pixels.
pub trait Renderer {
    /// Executes one draw with the registers as they stand. It may be put off until `finish`,
    /// so **it must not read guest memory after this returns**: later packets may change it.
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error>;

    /// Returns when every draw so far is done. The executor calls it before a packet that
    /// `needs_draws_done`, and at the end of every command buffer, stopped or not, and says
    /// why.
    fn finish(&mut self, why: Flush) -> Result<(), Error>;

    /// Starts every draw so far, and may return before they are done: the executor calls it
    /// for an end-of-pipe packet, whose write it puts off until they are. A renderer that
    /// answers no `drawing` must finish them here.
    fn send(&mut self, why: Flush) -> Result<(), Error> {
        self.finish(why)
    }

    /// What waits for the draws that `send` left running; `None` when it leaves none.
    fn drawing(&self) -> Option<Arc<dyn DrawsDone>> {
        None
    }
}

/// Why the draws before this packet must be done when it runs, if they must: it tells the CPU
/// that they are, or waits for something. An end-of-pipe write waits for them instead
/// (`deferred.rs`).
pub(super) fn needs_draws_done(opcode: u8) -> Option<Flush> {
    match opcode {
        EVENT_WRITE_END_OF_SHADER => Some(Flush::EndOfShader),
        WAIT_REGISTER_OR_MEMORY => Some(Flush::Wait),
        _ => None,
    }
}

/// The end of a command buffer, or a stop in it: the draws before it are done, and then the
/// writes they deferred are made. When they can't be, a stop is reported with both reasons,
/// and the writes are not made.
pub(super) fn finished(
    ran: Result<(), Error>,
    renderer: &mut dyn Renderer,
    memory: &Ordered<'_>,
) -> Result<(), Error> {
    let done = renderer.finish(Flush::BufferEnd).and_then(|()| {
        let settled = memory.deferred.settle(memory.memory);
        settled.map_err(|reason| Error::Submitted(format!("a deferred write: {reason}")))
    });
    if done.is_err() {
        memory.deferred.forget();
    }
    let Err(stop) = ran else {
        return done;
    };
    Err(match done {
        Ok(()) => stop,
        Err(error) => Error::Submitted(format!("{stop}; finishing the draws before it: {error}")),
    })
}
