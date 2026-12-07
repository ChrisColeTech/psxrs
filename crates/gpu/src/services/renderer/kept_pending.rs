//! A kept table's pending elements (`TableEntry::Pending`, `kept_budget.rs`): T#s whose
//! textures a use had no budget left to read, null on the device. A later use brings them, in
//! element order, while the budget lasts; one not changed in that use already, whose words are
//! the device's (they were brought with the element).

use std::collections::HashSet;

use super::{Budget, Kept, words_of};
use crate::model::Error;
use crate::services::renderer::request::{TableChange, TableEntry, TableUse};

pub(super) fn resumed(
    kept: Option<&Kept>,
    used: &mut TableUse,
    budget: &Budget,
    made: &mut dyn FnMut(u32, [u32; 8]) -> Result<TableEntry, Error>,
) -> Result<(), Error> {
    let Some(kept) = kept.filter(|it| !it.pending.is_empty()) else {
        return Ok(());
    };
    if !budget.may_read() {
        return Ok(());
    }
    let changed: HashSet<u32> = used.changes.iter().map(|it| it.element).collect();
    let mut pending: Vec<u32> = (kept.pending.iter().copied())
        .filter(|it| !changed.contains(it))
        .collect();
    pending.sort_unstable();
    let entry = used.key.entry_bytes() as usize;
    for element in pending {
        let at = element as usize * entry;
        let Some(chunk) = kept.bytes.get(at..at + entry) else {
            continue;
        };
        let words = words_of(chunk);
        let found = made(element, words)?;
        if matches!(found, TableEntry::Pending) {
            break;
        }
        used.changes.push(TableChange {
            element,
            words,
            entry: found,
        });
    }
    Ok(())
}
