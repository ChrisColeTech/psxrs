//! The compile scheduler: at most `jobs` units at once, largest first, each admitted only when the
//! free memory covers it on top of every unit already running plus a reserve, and no new unit after
//! the first error. Pure apart from the probe and the work it is handed, so it is tested with fakes.

use std::sync::{Condvar, Mutex};
use std::time::Duration;

use crate::constants::compile;

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub jobs: usize,
    pub reserve: u64,
    pub retry: Duration,
}

pub type Probe<'a> = &'a (dyn Fn() -> Result<u64, String> + Sync);
pub type Work<'a, T, R> = &'a (dyn Fn(T) -> Result<R, String> + Sync);
pub type Done<'a> = &'a (dyn Fn(usize, usize) + Sync);

/// The memory a unit of `source_bytes` of C is expected to need at its peak.
pub fn estimate(source_bytes: u64) -> u64 {
    compile::UNIT_BASE_BYTES + source_bytes.saturating_mul(compile::UNIT_BYTES_PER_SOURCE_BYTE)
}

/// Whether a unit with `need` bytes may start. With nothing running one unit always starts, so a
/// build on a machine short of memory still finishes, one unit at a time.
pub fn admit(available: u64, in_flight: u64, need: u64, reserve: u64, running: usize) -> bool {
    running == 0 || available.saturating_sub(in_flight) >= need.saturating_add(reserve)
}

struct State {
    next: usize,
    running: usize,
    in_flight: u64,
    finished: usize,
    failed: Option<String>,
}

struct Shared<'a, T, R> {
    /// Units in start order: largest first, ties by original index.
    needs: Vec<u64>,
    items: Mutex<Vec<Option<(usize, T)>>>,
    state: Mutex<State>,
    changed: Condvar,
    results: Mutex<Vec<(usize, R)>>,
    limits: Limits,
    probe: Probe<'a>,
    work: Work<'a, T, R>,
    done: Done<'a>,
}

/// Runs `work` over `units` (an item and its source size). Returns each result with the unit's
/// original index, or the first error. `done(finished, total)` is called after every unit.
pub fn run<T: Send, R: Send>(
    units: Vec<(T, u64)>,
    limits: Limits,
    probe: Probe<'_>,
    work: Work<'_, T, R>,
    done: Done<'_>,
) -> Result<Vec<(usize, R)>, String> {
    let mut order: Vec<(usize, T, u64)> = units
        .into_iter()
        .enumerate()
        .map(|(index, (item, bytes))| (index, item, bytes))
        .collect();
    order.sort_by(|left, right| right.2.cmp(&left.2).then(left.0.cmp(&right.0)));
    let shared = Shared {
        needs: order.iter().map(|unit| estimate(unit.2)).collect(),
        items: Mutex::new(
            order
                .into_iter()
                .map(|(i, item, _)| Some((i, item)))
                .collect(),
        ),
        state: Mutex::new(State {
            next: 0,
            running: 0,
            in_flight: 0,
            finished: 0,
            failed: None,
        }),
        changed: Condvar::new(),
        results: Mutex::new(Vec::new()),
        limits,
        probe,
        work,
        done,
    };
    std::thread::scope(|scope| {
        for _ in 0..limits.jobs.max(1) {
            scope.spawn(|| worker(&shared));
        }
    });
    let state = shared.state.into_inner().map_err(|_| poisoned())?;
    if let Some(error) = state.failed {
        return Err(error);
    }
    shared.results.into_inner().map_err(|_| poisoned())
}

fn poisoned() -> String {
    "scheduler lock poisoned".to_owned()
}

fn worker<T, R>(shared: &Shared<'_, T, R>) {
    while let Some(slot) = admit_next(shared) {
        let need = shared.needs[slot];
        let item = shared
            .items
            .lock()
            .ok()
            .and_then(|mut items| items[slot].take());
        let result = match item {
            Some((index, item)) => (shared.work)(item).map(|value| (index, value)),
            None => Err(poisoned()),
        };
        let Ok(mut state) = shared.state.lock() else {
            return;
        };
        state.running -= 1;
        state.in_flight -= need;
        match result {
            Ok(value) => {
                if let Ok(mut results) = shared.results.lock() {
                    results.push(value);
                }
                state.finished += 1;
                (shared.done)(state.finished, shared.needs.len());
            }
            Err(error) => {
                state.failed.get_or_insert(error);
            }
        }
        shared.changed.notify_all();
    }
}

/// Waits until the next unit fits, claims it and returns its slot; `None` when the queue is empty
/// or a unit has failed.
fn admit_next<T, R>(shared: &Shared<'_, T, R>) -> Option<usize> {
    let mut state = shared.state.lock().ok()?;
    loop {
        if state.failed.is_some() || state.next >= shared.needs.len() {
            return None;
        }
        let need = shared.needs[state.next];
        let available = match (shared.probe)() {
            Ok(value) => value,
            Err(error) => {
                state.failed.get_or_insert(error);
                shared.changed.notify_all();
                return None;
            }
        };
        let reserve = shared.limits.reserve;
        if admit(available, state.in_flight, need, reserve, state.running) {
            let slot = state.next;
            state.next += 1;
            state.running += 1;
            state.in_flight += need;
            return Some(slot);
        }
        state = shared
            .changed
            .wait_timeout(state, shared.limits.retry)
            .ok()?
            .0;
    }
}

#[cfg(test)]
#[path = "tests/schedule.rs"]
mod tests;
