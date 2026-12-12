//! A job handed to the binding threads behind the draws before it (ISSREF item 8b,
//! `compute_late.rs`).

use std::sync::Arc;

use os::GuestAccess;

use super::{BindState, Binds, locked};
use crate::model::Error;

impl Binds {
    /// Hands `job` to the threads behind every draw handed off before it and ahead of every
    /// one after it, with the pool and live reads (`Lender::lend_barrier`): a dispatch made
    /// later. Until the next drain, `late` says one may still be to run.
    pub fn hand_off_late(
        &mut self,
        memory: &dyn GuestAccess,
        job: impl FnOnce(&dyn GuestAccess, &mut BindState) -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        let state = Arc::clone(&self.state);
        let job = move |memory: &dyn GuestAccess| job(memory, &mut locked(&state));
        self.lender.lend_barrier(memory, job)?;
        self.late = true;
        Ok(())
    }

    /// Whether a job handed off late may not have run yet.
    pub fn late(&self) -> bool {
        self.late
    }
}
