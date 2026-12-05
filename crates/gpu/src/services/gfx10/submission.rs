//! Buffer entry preserves lifecycle cancellation across lazy device creation and packet work.
use super::{Checked, Core, Frame, HostSource, Outside, State, device, run};
use crate::{constants::HOST, formats::pm4, model::Error};
use os::{AgcDisplay, CommandBuffer, GuestAccess, RegistryError};
use std::sync::atomic::Ordering;

impl Core {
    /// Runs a graphics buffer, with the graphics state.
    pub(super) fn execute(
        &self,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        guest: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        let mut held = self.lock()?;
        self.execute_with(&mut held, buffer, display, guest)
    }

    /// Runs a compute buffer, with its queue's own state. The graphics state's lock is held
    /// too, so the two never run at once: a compute buffer runs between graphics buffers.
    pub(super) fn execute_compute(
        &self,
        queue: u32,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        guest: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        let _graphics = self.lock()?;
        let mut queues = self
            .compute
            .lock()
            .map_err(|_| RegistryError::new(HOST, "gfx10 compute queue", "the lock is poisoned"))?;
        let state = queues.entry(queue).or_default();
        self.execute_with(state, buffer, display, guest)
    }

    fn execute_with(
        &self,
        held: &mut Option<State>,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        guest: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        crate::services::gfx10_textures::buffer_starts();
        self.counts.submitted();
        self.points.fetch_add(1, Ordering::Relaxed);
        let refuse = |error: Error| {
            if matches!(error, Error::LifecycleStop(_)) {
                return error.into_registry("gfx10 submit");
            }
            let name = format!("the gfx10 buffer at {:#x}", buffer.address);
            RegistryError::new(HOST, "gfx10 submit", format!("{name}: {error}"))
        };
        // Resolve lazy creation with its typed lifecycle result before the string-only memory
        // guard. Thereafter the concrete Host's gate reports any racing close at device entry.
        let host = self.source.as_deref().map(HostSource::host).transpose()?;
        let source = host.map(|host| host as &dyn HostSource);
        let check = |address, bytes| device::check_memory((source, guest), address, bytes);
        let memory = Checked::new(guest, &check);
        let mut bytes = vec![0; buffer.bytes as usize];
        memory.read(buffer.address, &mut bytes)?;
        let words = pm4::words(&bytes).map_err(refuse)?;
        let state = match held {
            Some(state) => state,
            empty => empty.insert(State::new().map_err(refuse)?),
        };
        let outside = Outside {
            display,
            memory: &memory,
            guest,
            source,
            dispatches: &self.dispatches,
            counts: &self.counts,
            points: &self.points,
        };
        let first = Frame::new(buffer.address, words);
        let ended = device::finished(run(first, state, outside), source).map_err(refuse);
        self.counts.ended(ended.is_ok());
        ended
    }
}
