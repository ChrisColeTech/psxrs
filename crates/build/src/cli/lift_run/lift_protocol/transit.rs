//! Where an import's round trip goes, for the round-trip benchmark (`lift/tests/round_trip`).
//! Once enabled, every request is stamped with the time-stamp counter, which the lifted guest
//! reads too (`rdtsc` lowers to the host's), at each step of the host's side. The steps are:
//! the reader thread has its line, the main loop has the event, a worker has started it, the
//! call has returned, and the answer is written. The guest's own two stamps come in as two
//! spare argument registers (rsi, rdx), which the benchmark's guest fills. A run that never
//! enables it pays one load per step.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// One request's stamps, in counter ticks.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Record {
    pub request: u64,
    pub thread: u64,
    /// The guest's rsi and rdx at the call (the benchmark's guest stamps).
    pub rsi: u64,
    pub rdx: u64,
    pub read: u64,
    pub queued: u64,
    pub worker: u64,
    pub called: u64,
    pub written: u64,
}

/// A step after the reader's.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Step {
    Worker,
    Called,
    Written,
}

static RECORDS: OnceLock<Mutex<HashMap<u64, Record>>> = OnceLock::new();

/// Starts stamping requests.
#[cfg(test)]
pub(crate) fn enable() {
    RECORDS.get_or_init(Mutex::default);
}

/// The counter, when stamping is on.
pub(crate) fn now() -> Option<u64> {
    RECORDS.get().map(|_| crate::services::platform::ticks())
}

fn with(request: u64, change: impl FnOnce(&mut Record)) {
    if let Some(Ok(mut records)) = RECORDS.get().map(Mutex::lock) {
        let record = records.entry(request).or_default();
        record.request = request;
        change(record);
    }
}

/// The reader thread has a line; a request's is stamped.
pub(crate) fn read(line: &str) {
    let Some(at) = now() else {
        return;
    };
    let mut words = line.split(' ');
    if words.next() != Some("REQ") {
        return;
    }
    let field = |word: Option<&str>| word.and_then(|word| u64::from_str_radix(word, 16).ok());
    if let (Some(request), Some(thread)) = (field(words.next()), field(words.next())) {
        with(request, |record| {
            record.thread = thread;
            record.read = at;
        });
    }
}

/// A slot's worker has a request (protocol 2): it is the reader's step there.
#[cfg(windows)]
pub(crate) fn picked(request: u64, thread: u64, at: Option<u64>) {
    if let Some(at) = at {
        with(request, |record| {
            record.thread = thread;
            record.read = at;
        });
    }
}

/// The main loop had the request's event at `at` (from `now`); `args` are its registers.
pub(crate) fn queued(request: u64, at: Option<u64>, args: &dyn os::Args) {
    if let Some(at) = at {
        with(request, |record| {
            record.queued = at;
            record.rsi = args.integer(1).unwrap_or_default();
            record.rdx = args.integer(2).unwrap_or_default();
        });
    }
}

pub(crate) fn step(request: u64, step: Step) {
    let Some(at) = now() else {
        return;
    };
    with(request, |record| match step {
        Step::Worker => record.worker = at,
        Step::Called => record.called = at,
        Step::Written => record.written = at,
    });
}

/// Every record so far, by request, and none kept.
#[cfg(test)]
pub(crate) fn take() -> Vec<Record> {
    let Some(Ok(mut records)) = RECORDS.get().map(Mutex::lock) else {
        return Vec::new();
    };
    let mut all: Vec<Record> = records.drain().map(|(_, record)| record).collect();
    all.sort_by_key(|record| record.request);
    all
}
