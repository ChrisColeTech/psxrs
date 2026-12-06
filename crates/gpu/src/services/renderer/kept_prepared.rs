//! A kept table's use made for a draw that wasn't queued (`kept_tables.rs`): a draw that reads
//! memory a dispatch stored to is made again once that memory holds the image
//! (`stored_back.rs`), and o10's first use of GTA VI's table read its 18,000 changes once for
//! each build (4.4 s, then 2.1 s twice). The use is kept, its textures' bytes shared, and the
//! next build of a use from the same start takes it as it is while the table's memory is
//! unchanged since its look. A queued use drops it.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use os::GuestAccess;
use os::watch::Stamp;

use crate::services::renderer::request::{TableChange, TableKey, TableUse};

/// What a use starts from: the device's look and step, and the drawn targets' changes.
pub(super) type Start = (Option<Stamp>, u64, u64);

struct Prepared {
    start: Start,
    look: Stamp,
    changes: Vec<TableChange>,
}

#[derive(Default)]
pub(super) struct Prepare(Mutex<HashMap<TableKey, Prepared>>);

impl Prepare {
    /// The use kept for `key` from `start`, when its memory is unchanged since its look.
    pub fn take(&self, key: TableKey, start: Start, memory: &dyn GuestAccess) -> Option<TableUse> {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let found = kept.get(&key).filter(|it| it.start == start)?;
        let watched = memory.watch(key.address, key.bytes(), Some(found.look));
        let unchanged = watched.unchanged && watched.stamp.is_some();
        unchanged.then(|| TableUse {
            key,
            step: start.1,
            stamp: Some(found.look),
            targets: start.2,
            changes: found.changes.clone(),
        })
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
