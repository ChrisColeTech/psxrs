//! Doubts (`doubts.rs`) through branches, joins and loops.

use super::Translator;
use super::doubts::{Doubts, Layer, join};
use crate::model::ValueId;

/// A forward branch that hasn't joined yet: where it goes, and the predicate before it with
/// its doubts.
#[derive(Clone)]
pub(super) struct Fork {
    target: usize,
    active: ValueId,
    doubts: Vec<ValueId>,
}

impl Translator<'_> {
    /// A forward branch to `target` on the bits just read. `active` is the predicate before
    /// it.
    pub(super) fn fork(&mut self, target: usize, active: ValueId) {
        let taken = self.take_doubts();
        let doubts = self.doubts.active.clone();
        join(&mut self.doubts.active, &taken);
        let edge = self.doubts.edges.entry(target).or_default();
        join(edge, &self.doubts.active);
        self.doubts.forks.push(Fork {
            target,
            active,
            doubts,
        });
    }

    /// Whether the bits that a backward branch read, or the predicate, are in doubt.
    pub(super) fn branch_in_doubt(&mut self) -> bool {
        !self.take_doubts().is_empty() || !self.doubts.active.is_empty()
    }

    /// Branch edges joined at `offset`. `reached` says whether a lane could fall through.
    /// When every lane that a fork split is together again, the predicate and its doubts are
    /// what they were before the fork.
    pub(super) fn rejoin(&mut self, offset: usize, reached: bool) {
        if !reached {
            self.doubts.active.clear();
        }
        let edges = self.doubts.edges.remove(&offset).unwrap_or_default();
        join(&mut self.doubts.active, &edges);
        let active = self.active;
        let mut forks = self.doubts.forks.iter();
        let before = forks.find(|fork| fork.target == offset && fork.active == active);
        if let Some(before) = before.map(|fork| fork.doubts.clone()) {
            self.doubts.active = before;
        }
        self.doubts.forks.retain(|fork| fork.target != offset);
    }

    /// Whether a doubt is left that wasn't there in `earlier`, the state before a loop.
    pub(super) fn new_doubts(&self, earlier: &Doubts) -> bool {
        let active = &self.doubts.active;
        let left = active.iter().any(|bit| !earlier.active.contains(bit));
        left || self.doubts.layers.iter().any(|entry| {
            let before = earlier.layers.iter().find(|other| other.0 == entry.0);
            let known = |layer: &Layer| before.is_some_and(|old| old.1.contains(layer));
            entry
                .1
                .iter()
                .any(|layer| !layer.certain() && !known(layer))
        })
    }
}
