//! A compute dispatch made later, behind the binding threads (docs/waves/ISSREF.md item 8b,
//! FEED-FL.md step 3): the command thread no longer waits for every draw handed off before a
//! dispatch. Its program and words are found here, at its packet; the dispatch itself is handed
//! to the binding threads as a job that runs once every draw before it has been made and before
//! any draw after it is looked at (`Binds::hand_off_late`), so it meets guest memory and the
//! recorder's queue as it would have here.
//!
//! Until the next drain the dispatch may not have run, so the command thread asks nothing of
//! the compute state but in the threads' order: the dispatches' send before a direct draw goes
//! behind it too, and every other packet waits for it, as for the draws (`execution.rs`).
//! On only with `PSXRS_LATE_DISPATCH=1`, and never with the diagnostic watch or draws made on
//! the command thread. Off by default: on macOS the pier lost 9.7 ms with it (ISSREF.md, item
//! 8b's walks), the dispatches running in series with the looks on the looking thread.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use os::GuestAccess;
use shader::ShaderBinary;

use super::DeviceRenderer;
use super::binds::BindState;
use super::compute_state::DispatchState;
use crate::model::Error;

/// Whether dispatches are made later (`PSXRS_LATE_DISPATCH=1`; off otherwise).
fn switched_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_LATE_DISPATCH").as_deref() == Ok("1"))
}

pub(super) fn locked(compute: &Mutex<DispatchState>) -> MutexGuard<'_, DispatchState> {
    compute.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A dispatch found at its packet, to be made with the compute state and the binding state.
pub(super) struct Prepared {
    pub binary: ShaderBinary,
    pub resources: u32,
    pub number: u32,
    pub groups: [u32; 3],
    pub hash: u64,
}

impl Prepared {
    /// Makes the dispatch. One that wrote guest memory, or failed, leaves no texture read
    /// before it good.
    pub fn run(
        self,
        compute: &mut DispatchState,
        state: &mut BindState,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let BindState {
            pool,
            live,
            recorder,
        } = state;
        let recorder = &*recorder;
        let mut before = |stored: Option<&[(u64, u64)]>| live.before_dispatch(stored, recorder);
        let with: super::live_reads::With<'_> = (memory, recorder, &mut before);
        let words = (self.resources, self.number);
        let ran = compute.dispatch(&self.binary, words, self.groups, with, self.hash);
        if ran.is_err() || compute.wrote {
            pool.forget_textures();
        }
        ran
    }
}

impl DeviceRenderer {
    pub(super) fn compute(&self) -> MutexGuard<'_, DispatchState> {
        locked(&self.compute)
    }

    /// Whether this dispatch may be made later.
    pub(super) fn late_dispatches(&self) -> bool {
        switched_on() && !self.binds.inline() && crate::services::write_watch::watched().is_none()
    }

    /// Makes `prepared` now, after the draws before it, or (`late`) hands it to the binding
    /// threads behind them.
    pub(super) fn make(
        &mut self,
        prepared: Prepared,
        memory: &dyn GuestAccess,
        late: bool,
    ) -> Result<(), Error> {
        if late {
            let compute = Arc::clone(&self.compute);
            let job = move |memory: &dyn GuestAccess, state: &mut BindState| {
                prepared.run(&mut locked(&compute), state, memory)
            };
            self.binds.hand_off_late(memory, job)?;
            self.binds.unsent = true;
            return Ok(());
        }
        let mut state = self.binds.now("a dispatch")?;
        prepared.run(&mut locked(&self.compute), &mut state, memory)
    }

    /// The dispatches put off are sent: behind a dispatch made later when one may still be
    /// to run (a direct draw comes next, which goes behind it too), else here.
    pub(super) fn send_dispatches(
        &mut self,
        memory: Option<&dyn GuestAccess>,
    ) -> Result<(), Error> {
        match memory.filter(|_| self.binds.late()) {
            // Once queued, its send covers the draws after it until the next dispatch.
            Some(_) if !self.binds.unsent => Ok(()),
            Some(memory) => {
                let compute = Arc::clone(&self.compute);
                let job = move |_: &dyn GuestAccess, _: &mut BindState| locked(&compute).send();
                self.binds.hand_off_late(memory, job)?;
                self.binds.unsent = false;
                Ok(())
            }
            None => {
                if self.binds.late() {
                    self.binds.drain("a late dispatch")?;
                }
                self.compute().send()
            }
        }
    }
}
