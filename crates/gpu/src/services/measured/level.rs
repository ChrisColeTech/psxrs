//! How much is measured: nothing, the coarse timers the 10 s lines need (phases, packet runs,
//! draw packets, DMA, fences, waits, wave settles), or also the fine ones taken per read, per
//! binding and per look, and the draw path's inclusive scopes. The fine ones run thousands of
//! times a frame, and their clock reads were 5 to 7 of 47 busy samples of the command thread
//! at the pier (docs/waves/FLWIN.md §R2.2), so they wait for `PSXRS_LIFT_PROGRESS=2`.

use std::sync::atomic::{AtomicBool, Ordering};

use super::Span;

static ON: AtomicBool = AtomicBool::new(false);
static FINE: AtomicBool = AtomicBool::new(false);

pub(super) fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Whether the fine timers run too.
pub(super) fn fine() -> bool {
    FINE.load(Ordering::Relaxed)
}

/// Measures from now on: the coarse timers, and with `fine` the fine ones too.
pub fn start_measuring(fine: bool) {
    super::dispatch_cost::configure();
    FINE.store(fine, Ordering::Relaxed);
    ON.store(true, Ordering::Relaxed);
}

impl Span {
    /// A timer taken per read, per binding or per look, not per packet or per draw.
    pub(super) fn fine(self) -> bool {
        !matches!(
            self,
            Span::CommandReads
                | Span::Packets
                | Span::Draws
                | Span::DeviceSetup
                | Span::Frees
                | Span::Dma
                | Span::DataWrites
                | Span::Fences
                | Span::MemoryWaits
                | Span::ConstantEngine
                | Span::BufferEndWaits
                | Span::OverlapWaits
                | Span::WaitFlushes
                | Span::WaitSleeps
                | Span::WaveSettles
                | Span::Dispatches
        )
    }

    /// Whether this timer runs now.
    pub(super) fn measured(self) -> bool {
        on() && (fine() || !self.fine())
    }
}
