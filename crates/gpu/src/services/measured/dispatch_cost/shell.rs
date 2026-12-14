//! Primary command-thread shells, not diagnostic reconstructions or later recorder work.
use std::sync::atomic::{AtomicU64, Ordering};

use super::{enabled, group};

#[derive(Clone, Copy)]
pub(crate) enum Outcome {
    NoTarget,
    EmptyBefore,
    EmptyClamp,
    Error,
    Local,
    LocalError,
    Handoff,
    HandoffError,
}

const NAMES: [&str; 8] = [
    "no_target",
    "empty_before",
    "empty_clamp",
    "shell_error",
    "local",
    "local_error",
    "handoff",
    "handoff_error",
];

static OUTSIDE: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

#[derive(Debug, Default)]
pub(super) struct Counts([u64; NAMES.len()]);

impl Counts {
    pub(super) fn merge(&mut self, other: &Self) {
        for (mine, next) in self.0.iter_mut().zip(other.0) {
            *mine += next;
        }
    }

    pub(super) fn append(&self, lines: &mut Vec<String>) {
        lines.push(self.line("done"));
        let outside = Self(OUTSIDE.each_ref().map(|n| n.swap(0, Ordering::Relaxed)));
        lines.push(outside.line("outside_open_swap"));
    }

    fn line(&self, source: &str) -> String {
        let fields = NAMES
            .iter()
            .zip(self.0)
            .map(|(name, count)| format!("{name}={count}"))
            .collect::<Vec<_>>()
            .join(" ");
        let entered: u64 = self.0.iter().sum();
        let accepted: u64 = self.0[Outcome::Local as usize..].iter().sum();
        format!("draw-shell v=1 source={source} entered={entered} accepted={accepted} {fields}")
    }
}

impl Outcome {
    pub(crate) fn note(self) {
        if enabled() && group(|group, _| group.shells.0[self as usize] += 1).is_none() {
            OUTSIDE[self as usize].fetch_add(1, Ordering::Relaxed);
        }
    }

    pub(crate) fn local(ok: bool) -> Self {
        if ok { Self::Local } else { Self::LocalError }
    }

    pub(crate) fn handoff(ok: bool) -> Self {
        if ok {
            Self::Handoff
        } else {
            Self::HandoffError
        }
    }
}
