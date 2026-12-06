//! The renderer's side of the kept tables (`table_request.rs`): each table's bytes as the
//! device's array holds them, the write watch's look made before they were read (READS.md (g))
//! and how many changes were sent. A draw's use reads only the ranges written since that look
//! (`GuestAccess::written_since`), the whole table when memory can't say, and brings the
//! entries whose words differ. Nothing changes here until the draw is queued (`commit`): a
//! draw made again (`stored_back.rs`) or refused leaves each table as the device has it.

#[path = "kept_prepared.rs"]
mod prepared;
#[path = "kept_retarget.rs"]
mod retarget;
use prepared::Prepare;
use retarget::retargeted;

use std::collections::{HashMap, HashSet};

use os::GuestAccess;
use os::watch::Stamp;

use super::request::{Bound, DrawRequest, TableChange, TableEntry, TableKey, TableKind, TableUse};
use crate::model::Error;
use crate::services::measured::{self, Kind};

struct Kept {
    bytes: Vec<u8>,
    stamp: Option<Stamp>,
    step: u64,
    /// The elements brought as render targets, and the drawn targets' count of changes then.
    targets: HashSet<u32>,
    seen: u64,
}

/// The drawn targets' count of changes, and whether a T# shows one (`use_of`).
pub(crate) type Targets<'a> = (u64, &'a dyn Fn(&[u32; 8]) -> bool);

#[derive(Default)]
pub(crate) struct KeptTables {
    tables: HashMap<TableKey, Kept>,
    /// Uses made for draws not queued yet, for their next build (`kept_prepared.rs`).
    prepared: Prepare,
}

/// Reads `length` bytes at `start` into `into`.
fn read(memory: &dyn GuestAccess, start: u64, into: &mut [u8]) -> Result<(), Error> {
    measured::read(Kind::Descriptors, start, into.len() as u64, || {
        memory
            .read(start, into)
            .map_err(|error| Error::Guest(format!("a bindless table at {start:#x}: {error}")))
    })
}

impl KeptTables {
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
        if let Some(used) = self.prepared.take(key, begun, memory) {
            return Ok(used);
        }
        let length = key.bytes();
        let watched = memory.watch(key.address, length, since);
        let mut used = TableUse {
            key,
            step,
            stamp: watched.stamp,
            targets: targets.0,
            changes: Vec::new(),
        };
        if since.is_some() && watched.unchanged {
            retargeted(kept, &mut used, targets.1, &mut made)?;
            self.prepared.keep(begun, &used);
            return Ok(used);
        }
        let ranges = since.and_then(|since| memory.written_since(key.address, length, since));
        let ranges = ranges.unwrap_or_else(|| vec![(key.address, length)]);
        let entry = key.entry_bytes();
        for (start, bytes) in ranges {
            // Whole entries only: a range is pages, and an entry never crosses a page.
            let first = start.saturating_sub(key.address) / entry;
            let end = (start + bytes).saturating_sub(key.address).div_ceil(entry);
            let end = end.min(u64::from(key.entries));
            if first >= end {
                continue;
            }
            let mut now = vec![0; ((end - first) * entry) as usize];
            read(memory, key.address + first * entry, &mut now)?;
            for (index, chunk) in (first..).zip(now.chunks_exact(entry as usize)) {
                let at = (index * entry) as usize;
                let before = kept.map(|it| &it.bytes[at..at + entry as usize]);
                let unchanged = match before {
                    Some(before) => before == chunk,
                    None => images && chunk.iter().all(|byte| *byte == 0),
                };
                if unchanged {
                    continue;
                }
                let words: [u32; 8] = std::array::from_fn(|word| {
                    let at = word * 4;
                    chunk
                        .get(at..at + 4)
                        .map_or(0, |it| u32::from_le_bytes([it[0], it[1], it[2], it[3]]))
                });
                let element = index as u32;
                let entry = made(element, words)?;
                used.changes.push(TableChange {
                    element,
                    words,
                    entry,
                });
            }
        }
        if kept.is_none() && !images {
            let element = key.entries;
            let entry = made(element, [0; 8])?;
            let words = [0; 8];
            used.changes.push(TableChange {
                element,
                words,
                entry,
            });
        }
        retargeted(kept, &mut used, targets.1, &mut made)?;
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
            match change.entry {
                TableEntry::Target(..) => kept.targets.insert(change.element),
                _ => kept.targets.remove(&change.element),
            };
        }
        kept.stamp = used.stamp;
        kept.seen = used.targets;
        kept.step += u64::from(!used.changes.is_empty());
    }
}

#[cfg(test)]
#[path = "tests/kept_tables.rs"]
mod tests;
