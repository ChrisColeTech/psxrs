//! The binding thread (`docs/waves/FLWIN-BIND.md`): the command thread hands each draw's shell
//! here, and this thread reads its guest memory, completes its request and queues it on the
//! recorder, in the order handed off. It owns the read pool and the live-read ranges while
//! draws are queued; the command thread takes them only once it has waited for every draw
//! handed off (`now`), at each point the ordering rules name.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use os::GuestAccess;

use super::binds_looks::{self, Looks};
use super::first_pass::Published;
use super::live_reads::LiveReads;
use super::pool::Pool;
use super::recorder::Recorder;
use super::request::DrawRequest;
use super::request_draw::Shell;
use super::{dispatch_trace, draw_log, request_reads};
use crate::model::Error;
use crate::services::phases::{Phase, timed};
use crate::services::platform::Lender;

/// What draws are made with, on whichever thread makes them.
pub(super) struct BindState {
    pub pool: Pool,
    pub live: LiveReads,
    /// The binding thread's own recorder handle, which waits for nothing before it queues.
    pub recorder: Recorder,
    /// The kept stamps the looks stage reads, published after each draw (`first_pass.rs`).
    pub published: Arc<Mutex<Published>>,
}

pub(super) struct Binds {
    lender: Lender,
    state: Arc<Mutex<BindState>>,
    /// Draws are made on the command thread (`PSXRS_DIAG_BIND=0`, or a draw survey, which
    /// goes on past a refused draw).
    inline: bool,
    /// The looks stage (FLWIN-REF L3), unless `PSXRS_DIAG_LOOKS=0` keeps the first pass here.
    looks: Option<Looks>,
}

fn locked(state: &Mutex<BindState>) -> MutexGuard<'_, BindState> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Binds {
    /// The thread, with `recorder` made to wait for it before it queues anything.
    pub fn new(recorder: &mut Recorder) -> Result<Self, Error> {
        let lender = Lender::new("gpu-binds")?;
        let one_stage = std::env::var("PSXRS_DIAG_LOOKS").is_ok_and(|it| it == "0");
        let looks = (!one_stage).then(|| Looks::new(recorder)).transpose()?;
        let published = looks.as_ref().map(Looks::published).unwrap_or_default();
        let state = BindState {
            pool: Pool::default(),
            live: LiveReads::default(),
            recorder: recorder.for_binds(),
            published,
        };
        recorder.drains(lender.thread());
        let off = std::env::var("PSXRS_DIAG_BIND").is_ok_and(|it| it == "0");
        let survey = std::env::var_os(crate::constants::DRAW_SURVEY_ENV).is_some();
        let state = Arc::new(Mutex::new(state));
        Ok(Self {
            lender,
            state,
            inline: off || survey,
            looks,
        })
    }

    /// Whether draws are made on the command thread.
    pub fn inline(&self) -> bool {
        self.inline
    }

    /// Hands the draw to the thread, which reads `memory` for it before the run ends.
    pub fn hand_off(&mut self, shell: Shell, memory: &dyn GuestAccess) -> Result<(), Error> {
        let state = Arc::clone(&self.state);
        // Its first pass on the looks stage, then the rest here (FLWIN-REF L3).
        let shell = match self.looks.as_mut() {
            Some(looks) => Err(looks.first_pass(shell, memory)?),
            None => Ok(shell),
        };
        self.lender.lend(memory, move |memory| {
            let shell = shell.or_else(binds_looks::waited)?;
            // A wave run this thread waits for is counted as a draw's (`PSXRS_DIAG_RETIRES`).
            crate::services::platform::because("a draw's reads");
            let mut state = locked(&state);
            let state = &mut *state;
            let request = built(shell, state, memory)?;
            timed(Phase::Binds, || {
                if request.writes_back() {
                    state.pool.keep_request(request);
                    return Err(Error::Request("a stored draw on the binding thread".into()));
                }
                state.live.note(&request);
                state.recorder.record(request)
            })
        })
    }

    /// Waits for every draw handed off (for `why`, counted), answering the first refused.
    pub fn drain(&mut self, why: &'static str) -> Result<(), Error> {
        // The looks stage first: every binding job then has its first pass to wait on.
        if let Some(looks) = self.looks.as_mut() {
            looks.drain(why)?;
        }
        self.lender.drain(why)
    }

    /// The pool and live reads, once every draw handed off has been made.
    pub fn now(&mut self, why: &'static str) -> Result<MutexGuard<'_, BindState>, Error> {
        self.drain(why)?;
        Ok(locked(&self.state))
    }
}

/// The draw's request with its reads made and checked, its buffers from the pool, the draws
/// recorded since the last one given back to the pool first.
pub(super) fn built(
    mut shell: Shell,
    state: &mut BindState,
    memory: &dyn GuestAccess,
) -> Result<DrawRequest, Error> {
    for recorded in state.recorder.returned() {
        state.pool.keep_request(recorded);
    }
    let sampled = shell.sampled.clone();
    let hashes = (shell.vertex.hash, shell.pixel.hash);
    let asked = (shell.first.as_mut()).map(|first| std::mem::take(&mut first.asked));
    let request = request_reads::reads(shell, &mut state.pool, &state.recorder, memory);
    // What the looks stage asked about, as this draw left it (`first_pass.rs`).
    if let Some(asked) = asked {
        let mut published = state
            .published
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        published.note(&mut state.pool, &asked);
    }
    let request = request.map_err(|error| named(error, hashes))?;
    draw_log::log(Some(&request));
    if let Err(error) = sampled.check(&request) {
        state.pool.keep_request(request);
        return Err(named(error, hashes));
    }
    dispatch_trace::drew();
    Ok(request)
}

/// A refusal names the draw's programs: it is answered a packet or more after the draw.
fn named(error: Error, (vertex, pixel): (u64, u64)) -> Error {
    match error {
        Error::Unsupported(what) => Error::Unsupported(format!(
            "{what} (a draw of programs {vertex:016x} and {pixel:016x})"
        )),
        other => other,
    }
}

#[cfg(test)]
#[path = "tests/binds.rs"]
mod tests;
