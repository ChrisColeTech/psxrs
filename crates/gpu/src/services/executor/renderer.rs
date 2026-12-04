//! What the executor hands its draws to, and when it needs them done.

use os::GuestAccess;

use super::deferred::Ordered;
use crate::constants::opcodes::{EVENT_WRITE_END_OF_SHADER, WAIT_REGISTER_OR_MEMORY};
use crate::model::{Draw, Error, Registers};
use crate::services::completion::Done;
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

    /// Submit prior draws; None means synchronous completion, Some owns their completion proof.
    fn send(&mut self, why: Flush) -> Result<Option<Done>, Error> {
        self.finish(why).map(|()| None)
    }
}

/// Why the draws before this packet must be done when it runs, if they must: it tells the CPU
/// that they are, or waits for something.
pub(super) fn needs_draws_done(opcode: u8) -> Option<Flush> {
    match opcode {
        EVENT_WRITE_END_OF_SHADER => Some(Flush::EndOfShader),
        WAIT_REGISTER_OR_MEMORY => Some(Flush::Wait),
        _ => None,
    }
}

/// The end of a command buffer, or a stop in it: the draws before it are done. When they can't
/// be, a stop is reported with both reasons.
pub(super) fn finished(
    ran: Result<(), Error>,
    renderer: &mut dyn Renderer,
    memory: &Ordered<'_>,
) -> Result<(), Error> {
    let done = renderer.finish(Flush::BufferEnd).and_then(|()| {
        crate::services::measured::spent(crate::services::measured::Span::BufferEndWaits, || {
            memory.settle()
        })
    });
    let Err(stop) = ran else {
        return done;
    };
    Err(match done {
        Ok(()) => stop,
        Err(error) => Error::Submitted(format!("{stop}; finishing the draws before it: {error}")),
    })
}
