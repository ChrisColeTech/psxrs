//! The binding threads (`docs/waves/FLWIN-BIND.md`, `docs/waves/BIND-FL.md`): the command
//! thread hands each draw's shell here, and two threads in a pipeline complete it in the order
//! handed off. The looking stage (`gpu-looks`) makes the draw's first pass: its descriptor
//! words and its batched write-watch look (`first_pass.rs`). The binding stage (`gpu-binds`)
//! takes those with the draw, reads its guest memory, completes its request and queues it on
//! the recorder. The binding stage owns the read pool and the live-read ranges while draws are
//! queued; the command thread takes them only once it has waited for every draw handed off on
//! both stages (`now`), at each point the ordering rules name.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use os::GuestAccess;

use super::first_pass::{IndexEnds, Looked, Looking};
use super::live_reads::LiveReads;
use super::pool::Pool;
use super::recorder::Recorder;
use super::request::{DrawRequest, TextureKey};
use super::request_draw::Shell;
use super::{dispatch_trace, draw_log, draw_looks, request_reads};
use crate::model::Error;
use crate::services::phases::{Phase, timed};
use crate::services::platform::Lender;

/// What draws are made with, on whichever thread makes them.
pub(super) struct BindState {
    pub pool: Pool,
    pub live: LiveReads,
    /// The binding thread's own recorder handle, which waits for nothing before it queues.
    pub recorder: Recorder,
}

/// The looking stage's state, and its own recorder handle (it asks which textures are targets
/// and kept images).
struct Looker {
    looking: Looking,
    recorder: Recorder,
}

pub(super) struct Binds {
    lender: Lender,
    state: Arc<Mutex<BindState>>,
    looker: Arc<Mutex<Looker>>,
    ends: Arc<Mutex<IndexEnds>>,
    /// Draws are made on the command thread (`PSXRS_DIAG_BIND=0`, or a draw survey, which
    /// goes on past a refused draw).
    inline: bool,
    /// A job handed off late since the last drain (`hand_off_late`).
    late: bool,
    /// A dispatch handed off late whose put-off runs no send behind it covers yet.
    pub unsent: bool,
}

fn locked<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Binds {
    /// The threads, with `recorder` made to wait for them before it queues anything.
    pub fn new(recorder: &mut Recorder) -> Result<Self, Error> {
        let lender = Lender::staged("gpu-looks", "gpu-binds")?;
        let state = BindState {
            pool: Pool::default(),
            live: LiveReads::default(),
            recorder: recorder.for_binds(),
        };
        let looking = Looking::default();
        let ends = Arc::clone(&looking.ends);
        let looker = Looker {
            looking,
            recorder: recorder.for_binds(),
        };
        recorder.drains(lender.threads());
        let off = std::env::var("PSXRS_DIAG_BIND").is_ok_and(|it| it == "0");
        let survey = std::env::var_os(crate::constants::DRAW_SURVEY_ENV).is_some();
        Ok(Self {
            lender,
            state: Arc::new(Mutex::new(state)),
            looker: Arc::new(Mutex::new(looker)),
            ends,
            inline: off || survey,
            late: false,
            unsent: false,
        })
    }

    /// Whether draws are made on the command thread.
    pub fn inline(&self) -> bool {
        self.inline
    }

    /// Hands the draw to the threads, which read `memory` for it before the run ends: its
    /// first pass on the looking stage, then the rest on the binding stage.
    pub fn hand_off(&mut self, shell: Shell, memory: &dyn GuestAccess) -> Result<(), Error> {
        let (state, looker) = (Arc::clone(&self.state), Arc::clone(&self.looker));
        let ends = Arc::clone(&self.ends);
        let first = move |memory: &dyn GuestAccess| {
            crate::services::platform::because("a draw's looks");
            let looked = first_pass(&shell, &mut locked(&looker), memory);
            Ok((shell, looked))
        };
        let second = move |memory: &dyn GuestAccess, (shell, looked): (Shell, Looked)| {
            // A wave run this thread waits for is counted as a draw's (`PSXRS_DIAG_RETIRES`).
            crate::services::platform::because("a draw's reads");
            let mut state = locked(&state);
            let state = &mut *state;
            let request = made(shell, Some((looked, &ends)), state, memory)?;
            timed(Phase::Binds, || {
                if request.writes_back() {
                    state.pool.keep_request(request);
                    return Err(Error::Request("a stored draw on the binding thread".into()));
                }
                state.live.note(&request);
                state.recorder.record(request)
            })
        };
        self.lender.lend_staged(memory, first, second)
    }

    /// Hands `job` to the threads behind every draw handed off before it and ahead of every
    /// one after it, with the pool and live reads (`Lender::lend_barrier`): a dispatch made
    /// later (ISSREF item 8b). Until the next drain, `late` says one may still be to run.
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

    /// Waits for every draw handed off (for `why`, counted), answering the first refused.
    pub fn drain(&mut self, why: &'static str) -> Result<(), Error> {
        self.lender.drain(why)?;
        (self.late, self.unsent) = (false, false);
        Ok(())
    }

    /// The pool and live reads, once every draw handed off has been made.
    pub fn now(&mut self, why: &'static str) -> Result<MutexGuard<'_, BindState>, Error> {
        self.drain(why)?;
        Ok(locked(&self.state))
    }
}

/// The draw's first pass on the looking stage: its words and its answers, for its reads.
fn first_pass(shell: &Shell, looker: &mut Looker, memory: &dyn GuestAccess) -> Looked {
    let Looker { looking, recorder } = looker;
    let is_target = |address: u64| recorder.sampled_target(address, &shell.drawn);
    let kept = |key: &TextureKey| recorder.kept_texture(key);
    let device: super::bound::Device = (&is_target, &kept, &*recorder.host_spans, shell.gds);
    let robust = recorder.robust_buffers();
    let stages = (&shell.vertex, &shell.pixel);
    looking.begin();
    timed(Phase::Looks, || {
        draw_looks::look_once(&shell.draw, stages, memory, (device, robust), looking)
    });
    looking.looked()
}

/// The draw's request with its reads made and checked, its buffers from the pool, the draws
/// recorded since the last one given back to the pool first; its first pass made here.
pub(super) fn built(
    shell: Shell,
    state: &mut BindState,
    memory: &dyn GuestAccess,
) -> Result<DrawRequest, Error> {
    made(shell, None, state, memory)
}

/// `built`, its first pass made here or (`looked`) on the looking stage.
fn made(
    shell: Shell,
    looked: Option<(Looked, &Mutex<IndexEnds>)>,
    state: &mut BindState,
    memory: &dyn GuestAccess,
) -> Result<DrawRequest, Error> {
    for recorded in state.recorder.returned() {
        state.pool.keep_request(recorded);
    }
    let sampled = shell.sampled.clone();
    let hashes = (shell.vertex.hash, shell.pixel.hash);
    let reading = (&mut state.pool, looked);
    let request = request_reads::reads(shell, reading, &state.recorder, memory);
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
