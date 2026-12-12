//! Unchanged answers kept across draws (FLWIN-REF R5a). A look that found every page of its
//! range unchanged since its stamp answers the same for as long as no page of guest memory
//! could have changed. An armed page changes only by a runner fault, a host write made with
//! it disarmed (`Push::changes`), a device write told to the tracker (`device_writes`), or a
//! `MAP`, `UNMAP` or `PROTECT` (`started`, `finished`, `unranged`). So the answers are kept
//! with the generation of all of those read before their report, and are all dropped once it
//! moves. A page that is not armed (a hot or untracked one) is reported written at every
//! look, so an answer over it is never unchanged, and never kept. Only with the push model:
//! the write watch's flags count nothing.

use std::collections::HashMap;
use std::sync::PoisonError;
use std::sync::atomic::Ordering;

use os::watch::Watched;

use super::Tracker;
use super::many::Look;
use crate::services::platform::ProcessMemory;

/// The most answers kept; past it they all go.
const MOST: usize = 1 << 16;

/// Everything that can change an armed page, as counts.
pub(super) type Generation = [u64; 5];

/// A look as a key: its range and the stamp it compares with.
type Key = (u64, u64, u64, u64);

#[derive(Default)]
pub(super) struct Memo {
    generation: Option<Generation>,
    answers: HashMap<Key, Watched>,
}

fn key(&(address, length, since): &Look) -> Option<Key> {
    let since = since?;
    Some((address, length, since.epoch, since.layout))
}

impl Memo {
    /// The answers kept are those of generation `now`: any others are dropped.
    pub(super) fn at(&mut self, now: Generation) {
        if self.generation != Some(now) {
            self.answers.clear();
            self.generation = Some(now);
        }
    }

    pub(super) fn get(&self, look: &Look) -> Option<Watched> {
        self.answers.get(&key(look)?).copied()
    }

    /// Keeps an answer when it is unchanged.
    pub(super) fn keep(&mut self, look: &Look, answer: Watched) {
        let Some(key) = key(look).filter(|_| answer.unchanged && answer.stamp.is_some()) else {
            return;
        };
        if self.answers.len() >= MOST {
            self.answers.clear();
        }
        self.answers.insert(key, answer);
    }
}

impl Tracker {
    /// The generation now, with the push model's block ready; none otherwise.
    fn generation(&self) -> Option<Generation> {
        let push = self.push.as_ref().filter(|push| push.ready())?;
        let load = |count: &std::sync::atomic::AtomicU64| count.load(Ordering::SeqCst);
        Some([
            push.changes(),
            load(&self.device_writes),
            load(&self.started),
            load(&self.finished),
            load(&self.unranged),
        ])
    }

    /// Answers each of `looks` as `report_many` would: a kept answer where the generation
    /// has not moved since it was made, one report for the rest.
    pub(crate) fn watch_many(
        &self,
        memory: &ProcessMemory,
        base: u64,
        looks: &[Look],
    ) -> Vec<Watched> {
        let Some(now) = self.generation() else {
            return self.report_many(memory, base, looks);
        };
        let mut memo = self.memo.lock().unwrap_or_else(PoisonError::into_inner);
        memo.at(now);
        let mut answers: Vec<Option<Watched>> = looks.iter().map(|it| memo.get(it)).collect();
        let asked: Vec<Look> = (looks.iter().zip(&answers))
            .filter(|(_, answer)| answer.is_none())
            .map(|(look, _)| *look)
            .collect();
        if asked.is_empty() {
            return answers.into_iter().flatten().collect();
        }
        let mut fresh = self.report_many(memory, base, &asked).into_iter();
        for (look, answer) in looks.iter().zip(answers.iter_mut()) {
            if answer.is_none() {
                let made = fresh.next().unwrap_or_else(Watched::unknown);
                memo.keep(look, made);
                *answer = Some(made);
            }
        }
        answers
            .into_iter()
            .map(|it| it.unwrap_or_default())
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/write_watch_memo.rs"]
mod tests;
