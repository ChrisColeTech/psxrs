//! A kept table's ranges read for a use (`kept_tables.rs`): whole entries of the pages written,
//! each whose words differ from the device's made into a change.

use os::GuestAccess;

use super::Kept;
use crate::model::Error;
use crate::services::measured::{self, Kind};
use crate::services::renderer::request::{TableChange, TableEntry, TableKey, TableKind, TableUse};

/// Reads `length` bytes at `start` into `into`.
fn read(memory: &dyn GuestAccess, start: u64, into: &mut [u8]) -> Result<(), Error> {
    measured::read(Kind::Descriptors, start, into.len() as u64, || {
        memory
            .read(start, into)
            .map_err(|error| Error::Guest(format!("a bindless table at {start:#x}: {error}")))
    })
}

/// The whole entries of `key` a range of pages holds, as a range of elements.
pub(super) fn entries_in(key: TableKey, (start, bytes): (u64, u64)) -> std::ops::Range<u64> {
    let entry = key.entry_bytes();
    // A range is pages, and an entry never crosses a page.
    let first = start.saturating_sub(key.address) / entry;
    let end = (start + bytes).saturating_sub(key.address).div_ceil(entry);
    first..end.min(u64::from(key.entries))
}

/// An entry's eight words, from its bytes (an S#'s four, then zeros).
pub(super) fn words_of(chunk: &[u8]) -> [u32; 8] {
    std::array::from_fn(|word| {
        let at = word * 4;
        chunk
            .get(at..at + 4)
            .map_or(0, |it| u32::from_le_bytes([it[0], it[1], it[2], it[3]]))
    })
}

/// Each entry of `ranges` whose words differ from the device's (`kept`; a new table of T#s is
/// zeros), made by `made` and added to `used`.
pub(super) fn read_ranges(
    (kept, memory): (Option<&Kept>, &dyn GuestAccess),
    ranges: Vec<(u64, u64)>,
    used: &mut TableUse,
    made: &mut dyn FnMut(u32, [u32; 8]) -> Result<TableEntry, Error>,
) -> Result<(), Error> {
    let key = used.key;
    let images = matches!(key.kind, TableKind::Images(_));
    let entry = key.entry_bytes();
    for range in ranges {
        let elements = entries_in(key, range);
        if elements.is_empty() {
            continue;
        }
        let mut now = vec![0; ((elements.end - elements.start) * entry) as usize];
        read(memory, key.address + elements.start * entry, &mut now)?;
        for (index, chunk) in elements.zip(now.chunks_exact(entry as usize)) {
            let at = (index * entry) as usize;
            let before = kept.map(|it| &it.bytes[at..at + entry as usize]);
            let unchanged = match before {
                Some(before) => before == chunk,
                None => images && chunk.iter().all(|byte| *byte == 0),
            };
            if unchanged {
                continue;
            }
            let (element, words) = (index as u32, words_of(chunk));
            let entry = made(element, words)?;
            used.changes.push(TableChange {
                element,
                words,
                entry,
            });
        }
    }
    Ok(())
}
