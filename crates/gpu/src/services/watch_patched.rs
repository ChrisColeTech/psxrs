//! Patched uses (docs/waves/AUDIT-EXEC.md, page-granular re-reads): a changed range whose kept
//! bytes had only the pages written since read again. Skipping uses them; checking also reads
//! the whole range and compares, and **patched bytes that differ from the full read are a
//! disagreement**, named on stderr like the watch's own.

use std::sync::atomic::{AtomicU64, Ordering};

use super::{KINDS, Watching};

/// Per kind: used as patched (skipping), and checked: same bytes, different bytes.
static PATCHED: [[AtomicU64; 3]; KINDS] = [const { [const { AtomicU64::new(0) }; 3] }; KINDS];
const NAMED: u64 = 16;

/// A patched use: `checked` is whether a full read matched, or `None` when the run skips.
pub(crate) fn note_patched(kind: Watching, checked: Option<bool>, (address, count): (u64, u64)) {
    let slot = match checked {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    };
    let before = PATCHED[kind as usize][slot].fetch_add(1, Ordering::Relaxed);
    if slot == 2 && before < NAMED {
        eprintln!(
            "lift watch check: DISAGREEMENT: the patched {} at {address:#x}+{count:#x} differs \
             from a full read",
            kind.name()
        );
    }
}

/// The patched counts of every kind that had one, a line each.
pub(super) fn lines() -> String {
    let kinds = [
        Watching::Textures,
        Watching::Streams,
        Watching::Indices,
        Watching::Buffers,
    ];
    kinds
        .into_iter()
        .filter_map(|kind| {
            let [used, same, different] = PATCHED[kind as usize]
                .each_ref()
                .map(|count| count.load(Ordering::Relaxed));
            (used + same + different > 0).then(|| {
                format!(
                    "lift progress watch check: patched {} uses: {used} used; checked: same \
                     bytes {same}, different {different} = disagreements\n",
                    kind.name()
                )
            })
        })
        .collect()
}
