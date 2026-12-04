//! Which imports a run's guest threads call most, and how long the host takes to answer them
//! (a call that waits counts its wait): part of `PSXRS_LIFT_PROGRESS`.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

/// How many of the most called functions, and of the threads that call most, are named.
const SHOWN: usize = 8;
/// Main and the first job threads are always named: a slow frame is theirs.
const FIRST_THREADS: u64 = 5;
/// The guest's main thread, whose imports are all named, most called first.
const MAIN_THREAD: u64 = 1;

/// By guest thread, library and NID. A name is found by a search through them all, so it is
/// looked up for a line and not for a call.
#[derive(Default)]
pub(super) struct Called(HashMap<(u64, String, String), (u64, Duration)>);

fn add(total: &mut (u64, Duration), count: u64, took: Duration) {
    total.0 += count;
    total.1 += took;
}

type Function = ((u64, String, String), (u64, Duration));

fn named<'a>(functions: impl Iterator<Item = &'a Function>) -> String {
    let each = functions.map(|((thread, library, nid), (count, took))| {
        let name = os::nid_name(library, nid).unwrap_or(nid);
        format!("{count} {name} (thread {thread}, {} ms)", took.as_millis())
    });
    each.collect::<Vec<_>>().join(", ")
}

impl Called {
    pub(super) fn add(&mut self, thread: u64, library: &str, nid: &str, took: Duration) {
        let function = (thread, library.to_owned(), nid.to_owned());
        add(self.0.entry(function).or_default(), 1, took);
    }

    /// The most called functions, then each thread's calls in all; the next line starts from
    /// nothing.
    pub(super) fn take(&mut self) -> String {
        let mut all: Vec<_> = self.0.drain().collect();
        let mut threads = BTreeMap::<u64, (u64, Duration)>::new();
        for ((thread, _, _), (count, took)) in &all {
            add(threads.entry(*thread).or_default(), *count, *took);
        }
        all.sort_by(|left, right| {
            (Reverse(left.1.0), &left.0).cmp(&(Reverse(right.1.0), &right.0))
        });
        let functions = named(all.iter().take(SHOWN));
        // Every import of the main thread: what its frame spends outside game code.
        let on_main = |((thread, _, _), _): &&Function| *thread == MAIN_THREAD;
        let main = named(all.iter().filter(on_main));
        // What the first threads wait for: few calls, so not among the most called.
        all.retain(|((thread, _, _), _)| *thread <= FIRST_THREADS);
        all.sort_by(|left, right| {
            (Reverse(left.1.1), &left.0).cmp(&(Reverse(right.1.1), &right.0))
        });
        let longest = named(all.iter().take(SHOWN));
        let mut busiest: Vec<_> = threads.into_iter().collect();
        busiest.sort_by_key(|(thread, (count, _))| (Reverse(*count), *thread));
        let threads = busiest.iter().enumerate();
        let threads =
            threads.filter(|(place, (thread, _))| *place < SHOWN || *thread <= FIRST_THREADS);
        let threads = threads.map(|(_, (thread, (count, took)))| {
            format!("{thread}: {count} calls {} ms", took.as_millis())
        });
        let threads = threads.collect::<Vec<_>>().join(", ");
        format!(
            "most: {functions}; longest of the first threads: {longest}; threads: {threads}; \
             main thread: {main}"
        )
    }
}

#[cfg(test)]
#[path = "../tests/called.rs"]
mod tests;
