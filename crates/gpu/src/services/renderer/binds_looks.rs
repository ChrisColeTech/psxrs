//! The looks stage (FLWIN-REF L3): a thread of its own (`gpu-looks`) makes each draw's first
//! pass (`draw_looks::look_once`) from its shell and the lent guest memory, and gives the
//! shell back with it (`Shell::first`) through a channel of its own, which the binding
//! stage's job for the same draw waits on. A first pass reads guest memory (the descriptor
//! words) and asks the write watch, and the binding stage's reads come after it, so a
//! draw's order of reads is as before; only another draw's work runs beside it.
//!
//! Every looks job is followed by its binding job, queued with it: a drain of the binding
//! stage has waited for every looks job before it. A looks job always answers its channel, a
//! refusal too, so a binding job never waits for an answer that can't come; a looks job
//! dropped unrun drops its sender, and the binding job's wait ends with an error.

use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};

use os::GuestAccess;

use super::bound;
use super::draw_looks;
use super::first_pass::{LooksState, Published};
use super::recorder::Recorder;
use super::request_draw::Shell;
use crate::model::Error;
use crate::services::phases::{Phase, timed};
use crate::services::platform::Lender;

/// What a binding job waits on: its draw's shell, with the first pass made, or the refusal.
pub(super) type Made = Receiver<Result<Shell, Error>>;

pub(super) struct Looks {
    lender: Lender,
    state: Arc<Mutex<LooksState>>,
    /// Asked which textures are targets and which images are kept, as the binding stage asks.
    recorder: Recorder,
}

impl Looks {
    pub fn new(recorder: &Recorder) -> Result<Self, Error> {
        Ok(Self {
            lender: Lender::new("gpu-looks")?,
            state: Arc::default(),
            recorder: recorder.for_binds(),
        })
    }

    /// The stamps the binding stage publishes for this stage's looks.
    pub fn published(&self) -> Arc<Mutex<Published>> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(&state.published)
    }

    /// Queues the draw's first pass, made with `memory`; the answer comes on the channel.
    pub fn first_pass(&mut self, shell: Shell, memory: &dyn GuestAccess) -> Result<Made, Error> {
        let (answer, made) = sync_channel(1);
        let (state, recorder) = (Arc::clone(&self.state), self.recorder.clone());
        self.lender.lend(memory, move |memory| {
            let shell = timed(Phase::Looks, || first(shell, &state, &recorder, memory));
            // The binding job may have been dropped after a refusal: nothing waits then.
            let _ = answer.send(Ok(shell));
            Ok(())
        })?;
        Ok(made)
    }

    /// Waits until every first pass queued has been made.
    pub fn drain(&mut self, why: &'static str) -> Result<(), Error> {
        self.lender.drain(why)
    }
}

/// The draw's first pass, made into its shell.
fn first(
    mut shell: Shell,
    state: &Mutex<LooksState>,
    recorder: &Recorder,
    memory: &dyn GuestAccess,
) -> Shell {
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    let is_target = |address: u64| recorder.sampled_target(address, &shell.drawn);
    let kept = |key: &super::request::TextureKey| recorder.kept_texture(key);
    let device: bound::Device = (&is_target, &kept, &*recorder.host_spans, shell.gds);
    let robust = recorder.robust_buffers();
    let stages = (&shell.vertex, &shell.pixel);
    draw_looks::look_once(&shell.draw, stages, memory, (device, robust), &mut *state);
    let made = state.handed();
    shell.first = Some(made);
    shell
}

/// The binding job's wait for its draw's first pass.
pub(super) fn waited(made: Made) -> Result<Shell, Error> {
    let gone = || Error::Request("a draw's first pass was never made".into());
    made.recv().map_err(|_| gone())?
}
