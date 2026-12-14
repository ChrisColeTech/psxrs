//! What each submission held, kept so a device loss can name it (FLWIN-REF round 5). Always on:
//! each pipeline a command buffer binds is noted with its program (a draw's two modules, a
//! dispatch's module key and guest program), in a short ring per command buffer; a submission
//! moves its buffer's ring into the last few submissions. On `ERROR_DEVICE_LOST` the device
//! fault report is followed by these submissions, oldest first, each marked by poll readiness.
//! Normally one lock and a few words per binding. Optional details: `in_flight_probe.rs`.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, PoisonError};

use ash::vk::{self, Handle};

use crate::services::completion::Done;

#[path = "in_flight_report.rs"]
pub(super) mod report;
pub(super) use report::lost;
#[path = "in_flight_probe.rs"]
pub(super) mod probe;

#[cfg(test)]
#[path = "tests/in_flight.rs"]
mod tests;

/// The submissions kept: more than can be in flight at once.
const KEPT_SUBMISSIONS: usize = 24;
/// The bindings kept of one submission: its last ones.
const KEPT_BINDINGS: usize = 48;
/// A draw of at least this many vertices (count times instances) is noted even when it binds
/// no pipeline of its own.
pub(crate) const LARGE_DRAW: u64 = 1 << 20;

/// What a binding runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Work {
    Draw,
    Wave,
    Lane,
    Compute,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Binding {
    work: Work,
    pipeline: u64,
    /// A dispatch's module key or a draw's vertex module.
    key: u64,
    /// A dispatch's guest program or a draw's pixel module.
    program: u64,
    groups: [u32; 3],
}

#[derive(Default)]
struct Recording {
    probe: Option<Box<probe::Trace>>,
    /// The last bindings, each with the times it was bound in a row.
    bindings: VecDeque<(Binding, u32)>,
    total: u64,
}

struct Submission {
    number: u64,
    /// Its place in the queue's order, once `vkQueueSubmit` has taken it: a submission is
    /// numbered when it is handed over, and the submit thread may hold it or put another
    /// first.
    queued: Option<u64>,
    buffer: u64,
    recording: Recording,
    done: Option<Done>,
}

#[derive(Default)]
struct State {
    open: HashMap<u64, Recording>,
    sent: VecDeque<Submission>,
    numbered: u64,
    queued: u64,
    /// A draw pipeline's vertex and pixel modules, by a hash of their SPIR-V.
    modules: HashMap<u64, [u64; 2]>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

thread_local! {
    pub(super) static PROGRAM: Cell<u64> = const { Cell::new(0) };
}

fn with<T>(work: impl FnOnce(&mut State) -> T) -> T {
    let mut held = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    work(held.get_or_insert_with(State::default))
}

/// The guest program this thread dispatches next: its wave or lane binding names it.
pub(crate) fn dispatching(program: u64) {
    PROGRAM.with(|it| it.set(program));
}

/// A hash of a module's SPIR-V, as the report names a draw's modules.
fn module_hash(words: &[u32]) -> u64 {
    let mut hasher = DefaultHasher::new();
    words.hash(&mut hasher);
    hasher.finish()
}

/// A draw pipeline was made of these vertex and pixel modules. With the shader dump's folder
/// set (`PSXRS_DIAG_SHADER_SPIRV`), each is also written there by the name the report gives
/// it, `<hash>-module.spv`, so a module the report names can be disassembled.
pub(crate) fn pipeline_made(pipeline: vk::Pipeline, stages: [Option<&[u32]>; 2]) {
    let modules = stages.map(|words| words.map_or(0, module_hash));
    if let Some(folder) = std::env::var_os("PSXRS_DIAG_SHADER_SPIRV") {
        for (words, hash) in stages.iter().zip(modules) {
            let bytes: Vec<u8> = words
                .iter()
                .flat_map(|it| it.iter())
                .flat_map(|word| word.to_le_bytes())
                .collect();
            let path = std::path::Path::new(&folder).join(format!("{hash:016x}-module.spv"));
            let _ = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(path, bytes));
        }
    }
    with(|state| state.modules.insert(pipeline.as_raw(), modules));
}

/// `buffer` binds `pipeline` for `work`: a dispatch's `key` and `groups`, or a draw's none.
pub(crate) fn bound(
    buffer: vk::CommandBuffer,
    work: Work,
    pipeline: vk::Pipeline,
    (key, groups): (u64, [u32; 3]),
) {
    let program = match work {
        Work::Draw => 0,
        _ => PROGRAM.with(Cell::get),
    };
    let binding = Binding {
        work,
        pipeline: pipeline.as_raw(),
        key,
        program,
        groups,
    };
    with(|state| state.bind(buffer.as_raw(), binding));
}

impl Recording {
    /// One more binding: counted with the last if it is the same, else kept after it.
    fn add(&mut self, binding: Binding) {
        self.total += 1;
        if let Some((last, times)) = self.bindings.back_mut()
            && *last == binding
        {
            *times += 1;
            return;
        }
        if self.bindings.len() == KEPT_BINDINGS {
            self.bindings.pop_front();
        }
        self.bindings.push_back((binding, 1));
    }
}

/// Keep the last 24 snapshots without polling or retaining fence owners in probe mode.
/// Otherwise prune poll-ready history as before. This never retires actual owners.
pub(super) fn sent(buffer: vk::CommandBuffer, done: &Done, proof: probe::Proof) {
    with(|state| {
        let mut recording = state.open.remove(&buffer.as_raw()).unwrap_or_default();
        let done = proof.is_none().then(|| done.clone());
        recording.arm(proof);
        state.numbered += 1;
        let ready = |it: &Submission| it.done.as_ref().is_some_and(Done::is_done);
        while state.sent.front().is_some_and(ready) {
            state.sent.pop_front();
        }
        if state.sent.len() == KEPT_SUBMISSIONS {
            state.sent.pop_front();
        }
        state.sent.push_back(Submission {
            number: state.numbered,
            queued: None,
            buffer: buffer.as_raw(),
            recording,
            done,
        });
    });
}

/// `vkQueueSubmit` took `buffers`: each one's latest submission gets the queue's next place.
pub(crate) fn submitted(buffers: &[vk::CommandBuffer]) {
    with(|state| {
        for buffer in buffers.iter().map(|it| it.as_raw()) {
            let latest = state.sent.iter_mut().rev().find(|it| it.buffer == buffer);
            if let Some(submission) = latest.filter(|it| it.queued.is_none()) {
                state.queued += 1;
                submission.queued = Some(state.queued);
            }
        }
    });
}
