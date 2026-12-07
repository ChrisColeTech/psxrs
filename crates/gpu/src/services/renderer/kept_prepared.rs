//! A kept table's use made for a draw that wasn't queued (`kept_tables.rs`): a draw that reads
//! memory a dispatch stored to is made again once that memory holds the image
//! (`stored_back.rs`), and o10's first use of GTA VI's table read its 18,000 changes once for
//! each build (4.4 s, then 2.1 s twice). The use is kept, its textures' bytes shared, and the
//! next build of a use from the same start takes it as its base: its changes, less those of
//! the entries written since its look, which are read again (o12: the game's threads write the
//! table between builds). A queued use drops it.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use os::watch::Stamp;

use super::entries_in;
use crate::services::renderer::request::{TableChange, TableEntry, TableKey, TableUse};

/// What a use starts from: the device's look and step, and the drawn targets' changes.
pub(super) type Start = (Option<Stamp>, u64, u64);

struct Prepared {
    start: Start,
    look: Stamp,
    changes: Vec<TableChange>,
}

#[derive(Default)]
pub(super) struct Prepare(Mutex<HashMap<TableKey, Prepared>>);

/// A base's changes less those of the entries in `ranges`, which are read again.
pub(super) fn rebased(
    changes: Vec<TableChange>,
    ranges: &[(u64, u64)],
    key: TableKey,
) -> Vec<TableChange> {
    let again = |element: u32| {
        let element = u64::from(element);
        ranges
            .iter()
            .any(|it| entries_in(key, *it).contains(&element))
    };
    changes
        .into_iter()
        .filter(|it| !again(it.element))
        .collect()
}

impl Prepare {
    /// The use kept for `key` from `start`: its look and its changes, each one that was the
    /// same T# as an earlier element (`TableEntry::As`) made that element's entry, so any
    /// change can be dropped without the others.
    pub fn base(&self, key: TableKey, start: Start) -> Option<(Stamp, Vec<TableChange>)> {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let found = kept.get(&key).filter(|it| it.start == start)?;
        let mut changes = found.changes.clone();
        let firsts: HashMap<u32, TableEntry> = (changes.iter())
            .filter(|it| !matches!(it.entry, TableEntry::As(_)))
            .map(|it| (it.element, it.entry.clone()))
            .collect();
        for change in &mut changes {
            if let TableEntry::As(first) = change.entry
                && let Some(entry) = firsts.get(&first)
            {
                change.entry = entry.clone();
            }
        }
        Some((found.look, changes))
    }

    /// Keeps a use made from `start` that brings changes, until its draw is queued.
    pub fn keep(&self, start: Start, used: &TableUse) {
        let (Some(look), false) = (used.stamp, used.changes.is_empty()) else {
            return;
        };
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let changes = used.changes.clone();
        kept.insert(
            used.key,
            Prepared {
                start,
                look,
                changes,
            },
        );
    }

    /// A queued use: the device has it now.
    pub fn queued(&self, key: &TableKey) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.remove(key);
    }
}
