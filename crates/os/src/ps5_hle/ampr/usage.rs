//! What the AMPR engines did, for a developer's progress line (as `audio_out::usage`): the
//! submissions finished and how long each took from its submission, the file reads, and how
//! long a queue's head waited on a command whose condition did not hold, by what it waited for.
//! A title that polls a read's completion waits on all of this (GTA VI's loads).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::buffer::Command;
use super::engine::{Queues, Shared};

static SUBMITTED: AtomicU64 = AtomicU64::new(0);
static FINISHED: AtomicU64 = AtomicU64::new(0);
static LATENCY_US: AtomicU64 = AtomicU64::new(0);
static LATENCY_MAX_US: AtomicU64 = AtomicU64::new(0);
static READS: AtomicU64 = AtomicU64::new(0);
static READ_BYTES: AtomicU64 = AtomicU64::new(0);
static READ_US: AtomicU64 = AtomicU64::new(0);
static READ_FILE_US: AtomicU64 = AtomicU64::new(0);
/// The slowest read: microseconds, file id, offset and size.
static SLOWEST: Mutex<Option<SlowRead>> = Mutex::new(None);
/// Microseconds a head waited, by engine, priority and what for.
static WAITS: Mutex<Option<HashMap<Blocked, u64>>> = Mutex::new(None);
/// Counter writes, by engine and counter.
static WRITES: Mutex<Option<HashMap<(&'static str, u64), u64>>> = Mutex::new(None);

/// What a queue's head waited for: a counter's index, or a guest word's address.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
pub enum Waited {
    Counter(u64),
    Word(u64),
}

/// A blocked head: its engine (`ampr-apr` or `ampr-amm`, which share the counters), its
/// priority, and what it waited for.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
pub struct Blocked {
    pub engine: &'static str,
    pub priority: usize,
    pub on: Waited,
}

/// One read: how long it took, its file id, offset and size.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SlowRead {
    pub us: u64,
    pub file: u32,
    pub offset: u64,
    pub size: u64,
}

/// The engines' use since the last `take`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AprUse {
    pub submitted: u64,
    pub finished: u64,
    pub latency_us: u64,
    pub latency_max_us: u64,
    pub reads: u64,
    pub read_bytes: u64,
    pub read_us: u64,
    /// Of `read_us`, the time in the host file reads (the rest opens files and writes guest
    /// memory).
    pub read_file_us: u64,
    pub slowest: Option<SlowRead>,
    pub amm: super::amm_time::AmmTime,
    /// Every wait's microseconds, most first.
    pub waits: Vec<(Blocked, u64)>,
    /// Counter writes: engine, counter and how many, by counter.
    pub writes: Vec<(&'static str, u64, u64)>,
}

fn micros(took: Duration) -> u64 {
    u64::try_from(took.as_micros()).unwrap_or(u64::MAX)
}

impl AprUse {
    pub fn take() -> Self {
        let swap = |counter: &AtomicU64| counter.swap(0, Ordering::Relaxed);
        let waits = WAITS.lock().unwrap_or_else(PoisonError::into_inner).take();
        let mut waits: Vec<(Blocked, u64)> = waits.unwrap_or_default().into_iter().collect();
        waits.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let writes = WRITES.lock().unwrap_or_else(PoisonError::into_inner).take();
        let writes = writes.unwrap_or_default().into_iter();
        let mut writes: Vec<_> = writes.map(|((at, index), n)| (at, index, n)).collect();
        writes.sort_by_key(|it| (it.1, it.0));
        Self {
            submitted: swap(&SUBMITTED),
            finished: swap(&FINISHED),
            latency_us: swap(&LATENCY_US),
            latency_max_us: swap(&LATENCY_MAX_US),
            reads: swap(&READS),
            read_bytes: swap(&READ_BYTES),
            read_us: swap(&READ_US),
            read_file_us: swap(&READ_FILE_US),
            slowest: SLOWEST
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
            amm: super::amm_time::take(),
            waits,
            writes,
        }
    }
}

pub(super) fn submitted() {
    SUBMITTED.fetch_add(1, Ordering::Relaxed);
}

/// A submission queued at `queued` is complete.
pub(super) fn finished(queued: Instant) {
    let took = micros(queued.elapsed());
    FINISHED.fetch_add(1, Ordering::Relaxed);
    LATENCY_US.fetch_add(took, Ordering::Relaxed);
    LATENCY_MAX_US.fetch_max(took, Ordering::Relaxed);
}

/// A read of `size` bytes of `file` at `offset` took `took`, `in_file` of it in the host file.
pub(super) fn read((file, offset, size): (u32, u64, u64), took: Duration, in_file: Duration) {
    let us = micros(took);
    READS.fetch_add(1, Ordering::Relaxed);
    READ_BYTES.fetch_add(size, Ordering::Relaxed);
    READ_US.fetch_add(us, Ordering::Relaxed);
    READ_FILE_US.fetch_add(micros(in_file), Ordering::Relaxed);
    let mut slowest = SLOWEST.lock().unwrap_or_else(PoisonError::into_inner);
    if slowest.is_none_or(|it| it.us < us) {
        *slowest = Some(SlowRead {
            us,
            file,
            offset,
            size,
        });
    }
}

/// A head waited `took`.
pub(super) fn waited(blocked: Blocked, took: Duration) {
    let mut waits = WAITS.lock().unwrap_or_else(PoisonError::into_inner);
    *waits
        .get_or_insert_with(HashMap::new)
        .entry(blocked)
        .or_default() += micros(took);
}

/// Engine `engine` wrote counter `index`.
pub(super) fn wrote(engine: &'static str, index: u8) {
    let mut writes = WRITES.lock().unwrap_or_else(PoisonError::into_inner);
    let key = (engine, u64::from(index));
    *writes
        .get_or_insert_with(HashMap::new)
        .entry(key)
        .or_default() += 1;
}

/// What a wait command waits for; `None` for any other command.
pub(super) fn of(command: &Command) -> Option<Waited> {
    match *command {
        Command::Wait {
            source,
            counter: true,
            ..
        } => Some(Waited::Counter(source)),
        Command::Wait { source, .. } => Some(Waited::Word(source)),
        _ => None,
    }
}

/// The worker's timed wait while every queue's head is blocked, noting it against what the
/// first head waits for.
pub(super) fn wait_noting<'a>(
    shared: &'a Shared,
    queues: MutexGuard<'a, Queues>,
    poll: Duration,
) -> Option<MutexGuard<'a, Queues>> {
    let mut heads = queues.iter().enumerate();
    let head = heads.find_map(|(priority, queue)| Some((priority, queue.front()?)));
    let on = head.and_then(|(priority, head)| {
        let on = of(&head.commands.get(head.next)?.1)?;
        Some(Blocked {
            engine: shared.name(),
            priority,
            on,
        })
    });
    let start = Instant::now();
    let next = shared.wake.wait_timeout(queues, poll).map(|it| it.0).ok();
    if let Some(on) = on {
        waited(on, start.elapsed());
    }
    next
}

#[cfg(test)]
#[path = "tests/usage.rs"]
mod tests;
