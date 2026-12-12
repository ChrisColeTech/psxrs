//! The dispatches recorded since the binding threads were last waited for
//! (`docs/waves/WAIT-FL.md` step 1). A dispatch does not wait for the draws handed off before
//! it: its program, its descriptors and its recording into the open wave run go on while the
//! binding threads read those draws' memory. What the dispatches need of the draws before
//! them is settled before their run is sent (`platform/wave_flight.rs` calls `settle` first),
//! before the command thread uses the recorder (`Recorder::quiet`), and before the next
//! packet that is not a dispatch (`dispatches_done`):
//!
//! - every draw before them has read its guest memory, so no run writes it first;
//! - the draws that read guest memory as they run, where one of the dispatches stores, are
//!   sent first (`LiveReads::before_dispatch`, with every dispatch's stores at once: no draw
//!   comes between dispatches without settling them);
//! - a texture read before a dispatch that wrote memory is not used again.
//!
//! The binding threads, meanwhile, never wait for the open run (`WaveFlight::before_host`):
//! it comes after their draws.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::binds::BindState;
use crate::model::Error;
use crate::services::platform::Drainer;

/// What the dispatches since the last settle noted.
#[derive(Default)]
pub(super) struct Noted {
    /// A dispatch asked for the live reads before its stores.
    asked: bool,
    /// One of them may store anywhere.
    anywhere: bool,
    stores: Vec<(u64, u64)>,
    /// One of them wrote guest memory.
    pub wrote: bool,
}

impl Noted {
    /// The stores the live reads are asked about: `None` when no dispatch asked, `Some(None)`
    /// when one may store anywhere.
    pub fn asked(&self) -> Option<Option<&[(u64, u64)]>> {
        self.asked
            .then(|| (!self.anywhere).then_some(&self.stores[..]))
    }
}

/// What a settle does with the binding threads' state once they are done: `settled`.
type Apply = Box<dyn Fn(&Noted) -> Result<(), Error> + Send + Sync>;

pub(super) struct Group {
    drainer: Drainer,
    apply: Apply,
    /// A dispatch was recorded since the last settle.
    pending: AtomicBool,
    noted: Mutex<Noted>,
}

impl Group {
    /// The group of the threads `drainer` waits for, whose state is `state`.
    pub fn new(drainer: Drainer, state: Arc<Mutex<BindState>>) -> Self {
        Self::applying(drainer, Box::new(move |noted| settled(&state, noted)))
    }

    fn applying(drainer: Drainer, apply: Apply) -> Self {
        Self {
            drainer,
            apply,
            pending: AtomicBool::new(false),
            noted: Mutex::default(),
        }
    }

    fn noted(&self) -> std::sync::MutexGuard<'_, Noted> {
        self.noted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A dispatch begins: what it needs of the draws before it is settled later.
    pub fn dispatching(&self) {
        self.pending.store(true, Ordering::Release);
    }

    /// The dispatch stores to `stored` (anywhere, for `None`): the draws that read there as
    /// they run go to the queue before its run.
    pub fn stores(&self, stored: Option<&[(u64, u64)]>) {
        let mut noted = self.noted();
        noted.asked = true;
        match stored {
            None => noted.anywhere = true,
            Some(stored) if !noted.anywhere => noted.stores.extend_from_slice(stored),
            Some(_) => {}
        }
    }

    /// The dispatch wrote guest memory.
    pub fn wrote(&self) {
        self.noted().wrote = true;
    }

    /// Settles the dispatches recorded since the last settle, if there are any: the draws
    /// handed off before them are waited for (counted under `why`) first.
    pub fn settle(&self, why: &'static str) -> Result<(), Error> {
        match self.pending.load(Ordering::Acquire) {
            true => self.settled(why),
            false => Ok(()),
        }
    }

    /// Waits for every draw handed off, then settles the dispatches recorded after them.
    pub fn settled(&self, why: &'static str) -> Result<(), Error> {
        self.drainer.drain(why)?;
        if !self.pending.swap(false, Ordering::AcqRel) {
            return Ok(());
        }
        let noted = std::mem::take(&mut *self.noted());
        match noted.asked || noted.wrote {
            true => (self.apply)(&noted),
            false => Ok(()),
        }
    }
}

/// The binding threads' state after the group: textures read before a write are forgotten,
/// and the draws that read live where the group stores are sent before its run.
fn settled(state: &Mutex<BindState>, noted: &Noted) -> Result<(), Error> {
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    let state = &mut *state;
    if noted.wrote {
        state.pool.forget_textures();
    }
    match noted.asked() {
        Some(stored) => state.live.before_dispatch(stored, &state.recorder),
        None => Ok(()),
    }
}

#[cfg(test)]
#[path = "tests/dispatch_group.rs"]
mod tests;
