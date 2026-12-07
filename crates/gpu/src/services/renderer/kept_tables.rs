//! The renderer's side of the kept tables (`table_request.rs`): each table's bytes as the
//! device's array holds them, the write watch's look made before they were read (READS.md (g))
//! and how many changes were sent. A draw's use reads only the ranges written since that look
//! (`GuestAccess::written_since`), the whole table when memory can't say, and brings the
//! entries whose words differ. Nothing changes here until the draw is queued (`commit`): a
//! draw made again (`stored_back.rs`) or refused leaves each table as the device has it, and
//! its use is the next build's base (`kept_prepared.rs`). New textures come as the budget
//! allows (`kept_budget.rs`); the rest are pending, and later uses bring them (`kept_pending.rs`).

#[path = "kept_pending.rs"]
mod pending;
#[path = "kept_prepared.rs"]
mod prepared;
#[path = "kept_ranges.rs"]
mod ranges;
#[path = "kept_retarget.rs"]
mod retarget;
use prepared::Prepare;
use ranges::{entries_in, read_ranges, words_of};
use retarget::retargeted;

use std::collections::{HashMap, HashSet};

use os::GuestAccess;
use os::watch::Stamp;

use super::kept_budget::Budget;
use super::request::{Bound, DrawRequest, TableChange, TableEntry, TableKey, TableKind, TableUse};
use crate::model::Error;

struct Kept {
    bytes: Vec<u8>,
    stamp: Option<Stamp>,
    step: u64,
    /// The elements brought as render targets, and the drawn targets' count of changes then.
    targets: HashSet<u32>,
    seen: u64,
    /// The elements brought as `Pending`: null on the device until a use brings them.
    pending: HashSet<u32>,
}

/// The drawn targets' count of changes, and whether a T# shows one (`use_of`).
pub(crate) type Targets<'a> = (u64, &'a dyn Fn(&[u32; 8]) -> bool);

#[derive(Default)]
pub(crate) struct KeptTables {
    tables: HashMap<TableKey, Kept>,
    /// Uses made for draws not queued yet, for their next build (`kept_prepared.rs`).
    prepared: Prepare,
    budget: Budget,
}

impl KeptTables {
    /// How many bytes of new textures uses may read now.
    pub fn budget(&self) -> &Budget {
        &self.budget
    }

    /// The draw's use of `key`: each entry whose words differ from the device's, made by
    /// `made` from its index and words. A new table of T#s starts as zeros, as the device's
    /// array of null images; a new one of S#s brings every element, the one past its entries
    /// (words of zeros) included, as the device's samplers are first written then.
    ///
    /// `targets` is the drawn targets' count of changes (`Rendered::changes`) and whether a
    /// T# shows one: when the count has changed since the device's table was made, every T#
    /// whose answer differs from when it was brought is brought again (a texture whose memory
    /// became a target, or the other way).
    pub fn use_of(
        &self,
        key: TableKey,
        (memory, targets): (&dyn GuestAccess, Targets<'_>),
        mut made: impl FnMut(u32, [u32; 8]) -> Result<TableEntry, Error>,
    ) -> Result<TableUse, Error> {
        let kept = self.tables.get(&key);
        let images = matches!(key.kind, TableKind::Images(_));
        let (since, step) = kept.map_or((None, 0), |it| (it.stamp, it.step));
        let begun = (since, step, targets.0);
        // A use made for a build not queued is this one's base: only what was written since
        // its look is read again.
        let base = self.prepared.base(key, begun);
        let look = base.as_ref().map(|it| it.0).or(since);
        let length = key.bytes();
        let watched = memory.watch(key.address, length, look);
        let mut used = TableUse {
            key,
            step,
            stamp: watched.stamp,
            targets: targets.0,
            changes: Vec::new(),
        };
        let unchanged = look.is_some() && watched.unchanged;
        let ranges = match unchanged {
            true => Some(Vec::new()),
            false => look.and_then(|look| memory.written_since(key.address, length, look)),
        };
        let ranges = match (base, ranges) {
            (Some((look, changes)), Some(ranges)) => {
                used.changes = prepared::rebased(changes, &ranges, key);
                if unchanged {
                    used.stamp = Some(look);
                }
                ranges
            }
            (_, Some(ranges)) => ranges,
            (_, None) => vec![(key.address, length)],
        };
        read_ranges((kept, memory), ranges, &mut used, &mut made)?;
        if kept.is_none() && !images {
            let (element, words) = (key.entries, [0; 8]);
            let entry = made(element, words)?;
            used.changes.push(TableChange {
                element,
                words,
                entry,
            });
        }
        retargeted(kept, &mut used, targets.1, &mut made)?;
        pending::resumed(kept, &mut used, &self.budget, &mut made)?;
        self.prepared.keep(begun, &used);
        Ok(used)
    }

    /// Takes the request's table uses as what the device has now: called once it is queued.
    pub fn commit(&mut self, request: &DrawRequest) {
        let stages = [Some(&request.vertex), request.pixel.as_ref()];
        let bound = stages.into_iter().flatten().flat_map(|stage| &stage.bound);
        let mut done = Vec::new();
        for (_, bound) in bound {
            let Bound::Table(used) = bound else {
                continue;
            };
            // Both stages may bind one table: its changes are sent once.
            if done.contains(&used.key) {
                continue;
            }
            done.push(used.key);
            self.prepared.queued(&used.key);
            self.take(used);
        }
    }

    /// One use's changes, as the device has them now.
    fn take(&mut self, used: &TableUse) {
        let entry = used.key.entry_bytes() as usize;
        let kept = self.tables.entry(used.key).or_insert_with(|| Kept {
            bytes: vec![0; used.key.bytes() as usize],
            stamp: None,
            step: 0,
            targets: HashSet::new(),
            seen: 0,
            pending: HashSet::new(),
        });
        // The element past the entries has no bytes in memory.
        let inside = used
            .changes
            .iter()
            .filter(|it| it.element < used.key.entries);
        for change in inside {
            let at = change.element as usize * entry;
            let words = change.words.iter().flat_map(|word| word.to_le_bytes());
            for (byte, value) in kept.bytes[at..at + entry].iter_mut().zip(words) {
                *byte = value;
            }
            let (target, pending) = match change.entry {
                TableEntry::Target(..) => (true, false),
                TableEntry::Pending => (false, true),
                _ => (false, false),
            };
            let element = change.element;
            _ = if target {
                kept.targets.insert(element)
            } else {
                kept.targets.remove(&element)
            };
            _ = if pending {
                kept.pending.insert(element)
            } else {
                kept.pending.remove(&element)
            };
        }
        kept.stamp = used.stamp;
        kept.seen = used.targets;
        kept.step += u64::from(!used.changes.is_empty());
    }
}

#[cfg(test)]
#[path = "tests/kept_bases.rs"]
mod bases;
#[cfg(test)]
#[path = "tests/kept_tables.rs"]
mod tests;
