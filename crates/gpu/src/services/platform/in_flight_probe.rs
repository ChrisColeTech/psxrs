//! Optional queue evidence. No guest reads, owner references, waits or output on the hot path.

use std::collections::VecDeque;
use std::fmt::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{Recording, State, with};
use ash::vk::{self, Handle};

#[path = "in_flight_generation.rs"]
mod generation;
pub(in crate::services::platform) use generation::{Generation, Proof, replacement};

const DRAWS: usize = 16;
const LANES: usize = 8;
pub(super) static MISSED: AtomicU64 = AtomicU64::new(0);

// The queue lock may be held. Never delay submission behind a report or a fence poll.
fn note(work: impl FnOnce(&mut State)) {
    if let Ok(mut held) = super::STATE.try_lock()
        && let Some(state) = held.as_mut()
    {
        work(state);
    } else {
        MISSED.fetch_add(1, Ordering::Relaxed);
    }
}

pub(in crate::services::platform) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_FLIGHT").as_deref() == Ok("1"))
}

#[derive(Clone, Default)]
pub(super) struct Trace {
    lanes: VecDeque<String>,
    proof: Proof,
    group: Proof,
    replacement: Option<i32>,
    draws: VecDeque<String>,
    attempt: Option<Attempt>,
    draw_wait: Option<bool>,
}

#[derive(Clone, Copy)]
struct Attempt {
    timeline: u64,
    before: u64,
    after: u64,
    chained: bool,
    early: bool,
    fence: u64,
    failure: Option<i32>,
}

impl Recording {
    fn trace(&mut self) -> &mut Trace {
        self.probe.get_or_insert_with(Box::default)
    }

    pub(super) fn details(&self, out: &mut String) {
        let Some(trace) = &self.probe else { return };
        trace.generation_text(out);
        for lane in &trace.lanes {
            let _ = writeln!(out, "    {lane}");
        }
        if let Some(ok) = trace.draw_wait {
            let _ = writeln!(out, "    draw slot wait succeeded: {ok}");
        }
        if let Some(a) = trace.attempt {
            let _ = writeln!(
                out,
                "    submit entered: timeline {:#x} {}->{} driver-chain {} early {} fence {:#x} \
                 failure {:?}",
                a.timeline, a.before, a.after, a.chained, a.early, a.fence, a.failure
            );
        }
        for draw in &trace.draws {
            let _ = writeln!(out, "    {draw}");
        }
    }
}

// Some test crates compile only the queue, without lane dispatches.
#[allow(dead_code)]
pub(in crate::services::platform) fn lane(buffer: vk::CommandBuffer, text: String) {
    let program = super::PROGRAM.with(std::cell::Cell::get);
    let entry = format!("lane program {program:016x} {text}");
    note(|state| {
        if let Some(recording) = state.open.get_mut(&buffer.as_raw()) {
            let lanes = &mut recording.trace().lanes;
            if lanes.len() == LANES {
                lanes.pop_front();
            }
            lanes.push_back(entry);
        }
    });
}

impl State {
    fn draw(&mut self, buffer: u64, ordinal: usize, text: String) {
        let recording = self.open.entry(buffer).or_default();
        let draws = &mut recording.trace().draws;
        if ordinal == 1 {
            draws.clear();
        }
        if draws.len() == DRAWS {
            draws.pop_front();
        }
        draws.push_back(text);
    }

    fn pending(&mut self, buffer: u64) -> Option<&mut Recording> {
        self.sent
            .iter_mut()
            .rev()
            .find(|it| it.buffer == buffer)
            .filter(|it| it.queued.is_none())
            .map(|it| &mut it.recording)
    }

    fn waited(&mut self, buffer: u64, success: bool) {
        if let Some(last) = self.sent.iter_mut().rev().find(|it| it.buffer == buffer) {
            last.recording.trace().draw_wait = Some(success);
        }
    }

    fn attempted(&mut self, buffers: &[vk::CommandBuffer], attempt: Attempt) {
        let group = self.group(buffers, attempt);
        for buffer in buffers {
            if let Some(recording) = self.pending(buffer.as_raw()) {
                let trace = recording.trace();
                trace.attempt = Some(attempt);
                if Some(buffer) != buffers.last() {
                    trace.group = group.clone();
                }
            }
        }
    }

    fn failed(&mut self, buffers: &[vk::CommandBuffer], error: vk::Result) {
        for buffer in buffers {
            if let Some(recording) = self.pending(buffer.as_raw())
                && let Some(attempt) = &mut recording.trace().attempt
            {
                attempt.failure = Some(error.as_raw());
            }
        }
    }
}

// The compute-only test crate compiles the queue but no render device.
#[allow(dead_code)]
pub(in crate::services::platform) fn draw(buffer: vk::CommandBuffer, ordinal: usize, text: String) {
    with(|state| state.draw(buffer.as_raw(), ordinal, text));
}

// Only the render crate path has draw slots. Called before any reuse of the slot.
#[allow(dead_code)]
pub(in crate::services::platform) fn waited(buffer: vk::CommandBuffer, success: bool) {
    note(|state| state.waited(buffer.as_raw(), success));
}

pub(in crate::services::platform) fn entering(
    buffers: &[vk::CommandBuffer],
    (timeline, before, after): (vk::Semaphore, u64, u64),
    chained: bool,
    early: bool,
    fence: vk::Fence,
) {
    let attempt = Attempt {
        timeline: timeline.as_raw(),
        before,
        after,
        chained,
        early,
        fence: fence.as_raw(),
        failure: None,
    };
    note(|state| state.attempted(buffers, attempt));
}

pub(in crate::services::platform) fn failed(buffers: &[vk::CommandBuffer], error: vk::Result) {
    note(|state| state.failed(buffers, error));
}

#[cfg(test)]
#[path = "tests/in_flight_probe.rs"]
mod tests;
