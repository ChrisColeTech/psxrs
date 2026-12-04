//! Clears on surfaces with HTILE wait in the open batch, each with its own sample count, until
//! something depends on them (P06, `docs/waves/X9-PRESENT.md`). Only `Cleared::check` reads
//! what a clear proved, and the query wraps only the clear, so nothing else in the batch
//! changes its count. Settling finishes the batch, then takes each clear in queue order: its
//! count, a second HTILE read, and a record only for an exact full clear. A pending clear is
//! never taken as cleared, and keeps the point it was queued at.

use os::GuestAccess;

use super::htile::{Cleared, read};
use crate::model::Error;
use crate::model::gfx10::surfaces::Target;
use crate::services::flushes::Flush;
use crate::services::platform::RenderDevice;
use crate::services::renderer::request::DrawRequest;

/// A clear in the open batch, not yet known to have covered its surface.
pub(super) struct Pending {
    pub target: Target,
    /// The last point before it where the CPU could act.
    pub point: u64,
    /// What the HTILE held when it was queued.
    pub before: Result<Vec<u8>, String>,
    /// Its count's token (`RenderDevice::record_counting`).
    pub token: u64,
    /// It is one rectangle: 3 vertices, 1 instance, with rectangle geometry.
    pub one: bool,
}

/// What settling needs from the device: finish what is recorded, then take counts.
pub(super) trait Counts {
    fn finish(&mut self) -> Result<(), Error>;
    fn count(&mut self, token: u64) -> Option<u64>;
}

impl Counts for RenderDevice {
    fn finish(&mut self) -> Result<(), Error> {
        RenderDevice::finish(self, Flush::Alone)
    }

    fn count(&mut self, token: u64) -> Option<u64> {
        RenderDevice::count(self, token)
    }
}

/// One rectangle: 3 vertices, 1 instance, with rectangle geometry. Its two triangles share no
/// pixel, so an exact count of width × height samples covers the surface.
pub(super) fn one(request: &DrawRequest) -> bool {
    request.geometry.is_some() && (request.count, request.instances) == (3, 1)
}

/// Whether a clear that `passed` this many samples covered the whole surface.
#[cfg(test)]
pub(super) fn covers(request: &DrawRequest, target: &Target, passed: Option<u64>) -> bool {
    covered(one(request), target, passed)
}

/// Whether a clear of one rectangle that passed this many samples covered the whole surface.
pub(super) fn covered(one: bool, target: &Target, passed: Option<u64>) -> bool {
    let (width, height) = (target.layout.width, target.layout.height);
    one && passed == Some(u64::from(width) * u64::from(height))
}

impl Cleared {
    pub(super) fn queue(&mut self, clear: Pending) {
        self.pending.push(clear);
    }

    /// Whether a clear of the surface at `address` is waiting.
    pub(super) fn waits_on(&self, address: u64) -> bool {
        self.pending.iter().any(|it| it.target.address == address)
    }

    /// Finishes the batch the waiting clears are in and records each one that covered its
    /// surface, in the order they were queued. Nothing to do when none waits.
    pub(super) fn settle(
        &mut self,
        device: &mut impl Counts,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        if self.pending.is_empty() {
            return Ok(());
        }
        device.finish()?;
        for clear in std::mem::take(&mut self.pending) {
            let passed = device.count(clear.token);
            if covered(clear.one, &clear.target, passed) {
                let after = read(&clear.target, memory);
                self.add(&clear.target, clear.point, clear.before, after);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/pending.rs"]
mod tests;
