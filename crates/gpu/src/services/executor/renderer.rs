//! What the executor hands its draws to, and when it needs them done.

use os::GuestAccess;

use super::deferred::Ordered;
use crate::constants::opcodes::WAIT_REGISTER_OR_MEMORY;
use crate::model::{Dispatch, Draw, Error, Registers};
use crate::services::completion::Done;
use crate::services::flushes::Flush;

/// A write of guest memory the command processor makes in order with the dispatches before it.
#[derive(Clone, Copy, Debug)]
pub enum QueuedWrite {
    /// An end-of-shader label after compute shaders (`CS_DONE`).
    Word { address: u64, value: u32 },
    /// A DMA packet's copy from memory to memory.
    Copy {
        source: u64,
        target: u64,
        bytes: u64,
    },
    /// A DMA packet's transfer into or out of the Global Data Share (`GdsWrite`).
    Gds(GdsWrite),
}

/// A DMA packet's transfer into or out of the GDS, made after everything sent before it,
/// draws too (docs/waves/FPS-FL.md step 2): `offset` is the GDS's, `bytes` the count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GdsWrite {
    /// The packet's own word, repeated.
    Fill { offset: u64, word: u32, bytes: u64 },
    /// Guest memory at `source` into the GDS.
    In {
        source: u64,
        offset: u64,
        bytes: u64,
    },
    /// The GDS, as the shaders before the packet leave it, into guest memory at `target`.
    Out {
        offset: u64,
        target: u64,
        bytes: u64,
    },
}

/// The device work in flight as the host's own reads and writes of guest memory see it
/// (docs/waves/W3.md §3).
pub trait DeviceWrites: Send + Sync {
    /// Returns once the host may read (or, with `write`, write) `length` bytes at `address`:
    /// the device work sent before now that may write them (or, for a write, use them) ended.
    fn before_host(&self, address: u64, length: u64, write: bool) -> Result<(), Error>;

    /// The proof that the device work sent so far has ended; none when none is in flight, or
    /// when it can't say (then a landing waits through `before_host` for all of it).
    fn sent(&self) -> Option<Done> {
        None
    }
}

/// What turns a draw into pixels.
pub trait Renderer {
    /// What the host's reads and writes of guest memory wait for, when the renderer leaves
    /// device work in flight past the packet that made it.
    fn device_writes(&self) -> Option<std::sync::Arc<dyn DeviceWrites>> {
        None
    }

    /// Executes one draw with the registers as they stand. It may be put off until `finish`,
    /// so **it must not read guest memory after this returns**: later packets may change it.
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error>;

    /// Executes one compute dispatch with the registers as they stand. It may be put off until
    /// `dispatches_done`, which the executor calls before any packet but another dispatch or a
    /// register write, so it may write guest memory through `memory`.
    fn dispatch(
        &mut self,
        _registers: &Registers,
        _dispatch: &Dispatch,
        _memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        Err(Error::Unsupported("a compute dispatch".to_owned()))
    }

    /// Returns when every dispatch put off so far has run to its end.
    fn dispatches_done(&mut self) -> Result<(), Error> {
        Ok(())
    }

    /// As `dispatches_done`, before a direct draw: a renderer that makes dispatches later may
    /// put the dispatches' send behind them, as the draw goes (ISSREF item 8b).
    fn dispatches_before_draw(&mut self, _memory: &dyn GuestAccess) -> Result<(), Error> {
        self.dispatches_done()
    }

    /// Whether the renderer puts a dispatch behind the draws handed off before it itself, so
    /// the executor need not wait for their reads at the dispatch's packet.
    fn orders_dispatches(&self) -> bool {
        false
    }

    /// A packet's write of guest memory after the dispatches put off: true when the device
    /// makes it once they end, in order with them; false when none is put off, and the
    /// executor makes it itself.
    fn after_dispatches(&mut self, _write: QueuedWrite) -> Result<bool, Error> {
        Ok(false)
    }

    /// What the writes it made after the dispatches (`after_dispatches`) leave in the dword at
    /// `address` once they run: `None` when none writes it, `Some(None)` when it can't say.
    fn queued_word(&self, _address: u64) -> Option<Option<u32>> {
        None
    }

    /// Returns when every draw so far is done. The executor calls it before a packet that
    /// `needs_draws_done`, and at the end of every command buffer, stopped or not, and says
    /// why.
    fn finish(&mut self, why: Flush) -> Result<(), Error>;

    /// Submit prior draws; None means synchronous completion, Some owns their completion proof.
    fn send(&mut self, why: Flush) -> Result<Option<Done>, Error> {
        self.finish(why).map(|()| None)
    }

    /// The end of a command buffer that ran whole: the work before it is on the device, done
    /// or not (the console's command processor goes on to the next buffer). Finishes it unless
    /// the renderer can send it.
    fn end_buffer(&mut self) -> Result<(), Error> {
        self.finish(Flush::BufferEnd)
    }

    /// The executor wrote guest memory, the address and byte count when it knows them: bytes
    /// a draw read before from there (from anywhere, for `None`) must not be used again.
    fn guest_wrote(&mut self, _written: Option<(u64, u64)>) {}

    /// The executor is about to write guest memory, at the address and byte count when it
    /// knows them: a draw queued before that reads that memory when it runs must run first.
    fn guest_writing(&mut self, _written: Option<(u64, u64)>) -> Result<(), Error> {
        Ok(())
    }

    /// The guest's DMA packet writes the Global Data Share at `offset`: once every draw queued
    /// before it is done, the bytes go into the one device GDS the shaders bind.
    fn gds_write(&mut self, _offset: u64, _bytes: &[u8]) -> Result<(), Error> {
        Err(Error::Unsupported("a GDS write".to_owned()))
    }

    /// The guest's packet consumes the Global Data Share at `offset`: after the draws queued
    /// before it are done, the bytes the shaders left come back.
    fn gds_read(&mut self, _offset: u64, _bytes: &mut [u8]) -> Result<(), Error> {
        Err(Error::Unsupported("a GDS read".to_owned()))
    }

    /// Returns once every draw handed off so far has read its guest memory. The executor
    /// calls it before a packet that may write guest memory or wait (`reads_order.rs`) and at
    /// the end of every run, whose memory they read (`docs/waves/FLWIN-BIND.md`).
    fn reads_done(&mut self, _why: &'static str) -> Result<(), Error> {
        Ok(())
    }
}

/// Why the draws before this packet must be done when it runs, if they must: it waits for
/// something. An end-of-shader write is sent and put off instead, as an end-of-pipe one is
/// (`operation.rs`).
pub(super) fn needs_draws_done(opcode: u8) -> Option<Flush> {
    match opcode {
        WAIT_REGISTER_OR_MEMORY => Some(Flush::Wait),
        _ => None,
    }
}

/// The end of a command buffer: one that ran whole is sent (`end_buffer`) and its put-off
/// writes whose batches are done land; the rest are carried (`deferred_carry.rs`). At a stop
/// the draws before it are done; when they can't be, it is reported with both reasons.
pub(super) fn finished(
    ran: Result<(), Error>,
    renderer: &mut dyn Renderer,
    memory: &Ordered<'_>,
    more: bool,
) -> Result<(), Error> {
    if ran.is_ok() {
        let span = crate::services::measured::Span::BufferEndWaits;
        // With more of the submission's buffers to follow, the last of them sends.
        let sent = if more { Ok(()) } else { renderer.end_buffer() };
        return sent.and_then(|()| crate::services::measured::spent(span, || memory.land_done()));
    }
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
