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
}
