//! A kept table's T#s looked at again when the drawn targets change (`kept_tables.rs`): a
//! texture whose memory became a render target, or a target that is memory again, keeps its
//! words, so only this finds it.

use std::collections::HashSet;

use super::Kept;
use crate::model::Error;
use crate::services::renderer::request::{TableChange, TableEntry, TableKind, TableUse};

/// When the drawn targets changed since the table was last brought: each T# not already
/// changed in this use whose answer to "shows a target" differs from its element's, brought
/// again.
pub(super) fn retargeted(
    kept: Option<&Kept>,
    used: &mut TableUse,
    shows_target: &dyn Fn(&[u32; 8]) -> bool,
    made: &mut dyn FnMut(u32, [u32; 8]) -> Result<TableEntry, Error>,
) -> Result<(), Error> {
    let Some(kept) = kept.filter(|it| it.seen != used.targets) else {
        return Ok(());
    };
    if !matches!(used.key.kind, TableKind::Images(_)) {
        return Ok(());
    }
    let changed: HashSet<u32> = used.changes.iter().map(|it| it.element).collect();
    let entries = kept.bytes.as_chunks::<32>().0.iter();
    for (element, chunk) in (0..).zip(entries) {
        if changed.contains(&element) || *chunk == [0; 32] {
            continue;
        }
        let words: [u32; 8] = std::array::from_fn(|word| {
            let at = word * 4;
            u32::from_le_bytes([chunk[at], chunk[at + 1], chunk[at + 2], chunk[at + 3]])
        });
        if shows_target(&words) != kept.targets.contains(&element) {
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
