//! W-READS' option (g) in checking mode (docs/waves/READS.md): every PS4 texture use asks the
//! write watch whether its range is unchanged since the look made before its kept bytes were
//! read, **and still reads and compares every byte**, which decides. This only counts what the
//! watch said against what the compare found. **An "unchanged" whose bytes differ is a
//! disagreement**, which would rule the skip out; each of the first few is named on stderr.
//! The counts are kept from the start of the run, for the progress line.

use std::sync::atomic::{AtomicU64, Ordering};

use os::watch::Watched;

/// Every texture use's look, by what the watch said and what the compare found.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WatchChecks {
    /// Memory couldn't say (an image without the write watch, or a failed report).
    pub unknown: u64,
    /// No earlier look to compare with: a texture with no kept bytes of its length.
    pub first: u64,
    /// The watch said changed: the bytes were the same, or differed.
    pub changed_same: u64,
    pub changed_different: u64,
    /// The watch said unchanged and every byte matched.
    pub agreed: u64,
    /// The watch said unchanged and the bytes differed.
    pub disagreed: u64,
}

static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

/// Disagreements named on stderr; the rest are only counted.
const NAMED: u64 = 16;

/// What one texture use found. `compared` is whether there were kept bytes of the range's
/// length to compare with, and `same` whether every byte matched them.
pub(crate) fn note(watched: &Watched, compared: bool, same: bool, (address, count): (u64, u64)) {
    let slot = slot(watched, compared, same);
    let before = COUNTS[slot].fetch_add(1, Ordering::Relaxed);
    if slot == DISAGREED && before < NAMED {
        eprintln!(
            "lift watch check: DISAGREEMENT: the texture at {address:#x}+{count:#x} was \
             unchanged by the write watch, but its bytes differ"
        );
    }
}

const DISAGREED: usize = 5;

/// Which count a use goes to, in `WatchChecks`' order.
fn slot(watched: &Watched, compared: bool, same: bool) -> usize {
    match (watched.stamp.is_some(), compared, watched.unchanged, same) {
        (false, _, _, _) => 0,
        (true, false, _, _) => 1,
        (true, true, false, true) => 2,
        (true, true, false, false) => 3,
        (true, true, true, true) => 4,
        (true, true, true, false) => DISAGREED,
    }
}

/// The counts since the run started.
pub fn watch_checks() -> WatchChecks {
    let count = |slot: usize| COUNTS[slot].load(Ordering::Relaxed);
    WatchChecks {
        unknown: count(0),
        first: count(1),
        changed_same: count(2),
        changed_different: count(3),
        agreed: count(4),
        disagreed: count(5),
    }
}

impl WatchChecks {
    /// The progress line, or nothing before the first texture use.
    pub fn line(&self) -> String {
        let total = self.unknown
            + self.first
            + self.changed_same
            + self.changed_different
            + self.agreed
            + self.disagreed;
        if total == 0 {
            return String::new();
        }
        format!(
            "lift progress watch check: {total} texture uses; {} unknown, {} with nothing to \
             compare, changed {} (same bytes {}, different {}), unchanged {} (same bytes {}, \
             different {} = disagreements)\n",
            self.unknown,
            self.first,
            self.changed_same + self.changed_different,
            self.changed_same,
            self.changed_different,
            self.agreed + self.disagreed,
            self.agreed,
            self.disagreed,
        )
    }
}

#[cfg(test)]
#[path = "tests/watch_check.rs"]
mod tests;
