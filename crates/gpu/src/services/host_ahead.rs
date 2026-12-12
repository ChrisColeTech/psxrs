//! Submits run ahead of the device (docs/waves/M7.md §28.8): a command thread's run sends its
//! buffers' draws and goes on; the end-of-pipe writes not done yet land at a later run's end,
//! or when the thread has nothing queued (`land`), and raise their interrupts then.

use os::{CommandBuffer, GraphicsEvent, GuestAccess, RegistryError};

use super::host::Host;
use crate::model::Error;

impl Host {
    /// Runs the buffers as a command thread does: their draws are sent, and the end-of-pipe
    /// writes not done yet are left for a later run or `land`.
    pub fn submit_ahead(
        &self,
        buffers: &[(CommandBuffer, CommandBuffer)],
        memory: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError> {
        self.run_buffers(buffers, memory)
            .map_err(|error| error.into_registry("submit"))
    }

    /// Lands every end-of-pipe write the runs left, waiting for their draws, and answers their
    /// interrupts: for a command thread with nothing queued.
    pub fn land(&self, memory: &dyn GuestAccess) -> Result<Vec<GraphicsEvent>, Error> {
        self.executor()?.land(memory)
    }

    /// As `land`, for a command thread with nothing queued. On a device whose labels land by
    /// event (ISSREF.md item 5) the landing thread lands those not done yet, and this waits
    /// for none (`Executor::land_idle`).
    pub fn land_idle(&self, memory: &dyn GuestAccess) -> Result<Vec<GraphicsEvent>, Error> {
        let by_event = self.lock().is_ok_and(|it| it.context().lands_by_event);
        self.executor()?.land_idle(memory, by_event)
    }

    /// From here on each end-of-pipe write lands when its draws are done on the device, on a
    /// thread of its own, and its interrupt goes to `events` then (`executor/lander.rs`). For
    /// a command thread, before its runs: asked again with the same two it does nothing.
    pub fn land_as_done(
        &self,
        memory: &std::sync::Arc<dyn GuestAccess>,
        events: &os::GraphicsEvents,
    ) -> Result<(), RegistryError> {
        let started = self
            .executor()
            .and_then(|mut it| it.land_as_done(memory, events));
        started.map_err(|error| error.into_registry("land as done"))
    }
}
