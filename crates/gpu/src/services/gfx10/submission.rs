//! Buffer entry preserves lifecycle cancellation across lazy device creation and packet work.
use super::{Checked, Core, Frame, HostSource, Outside, State, device, run};
use crate::{constants::HOST, formats::pm4, model::Error};
use os::{AgcDisplay, CommandBuffer, GuestAccess, RegistryError};
use std::sync::atomic::Ordering;

impl Core {
    pub(super) fn execute(
        &self,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        guest: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        let mut held = self.lock()?;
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
        let check = |address, bytes| device::check_memory(source, address, bytes);
        let memory = Checked::new(guest, &check);
        let mut bytes = vec![0; buffer.bytes as usize];
        memory.read(buffer.address, &mut bytes)?;
        let words = pm4::words(&bytes).map_err(refuse)?;
        let state = match &mut *held {
            Some(state) => state,
            empty => empty.insert(State::new().map_err(refuse)?),
        };
        let outside = Outside {
            display,
            memory: &memory,
            guest,
            source,
            counts: &self.counts,
            points: &self.points,
        };
        let first = Frame::new(buffer.address, words);
        let ended = device::finished(run(first, state, outside), source).map_err(refuse);
        self.counts.ended(ended.is_ok());
        ended
    }
}
