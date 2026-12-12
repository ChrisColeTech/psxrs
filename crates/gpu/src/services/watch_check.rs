//! W-READS' option (g) (docs/waves/READS.md): every texture or stream use asks the write watch
//! whether its range is unchanged since the look made before its kept bytes were read.
//!
//! - **Skipping** (the default): "unchanged" with kept bytes of the range's length uses those,
//!   with no read. Every other answer (unknown, nothing kept, changed) reads and compares in
//!   full, as before.
//! - **Checking** (`PSXRS_WATCH_CHECK` set): nothing is skipped; every use reads and compares,
//!   which decides, and the counts say what the watch said against what the compare found. **An
//!   "unchanged" whose bytes differ is a disagreement**; each of the first few is named on
//!   stderr. That is how a title, or a new path, is audited before the skip is trusted for it.
//!
//! The counts are kept from the start of the run, by kind, for the progress line.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use os::watch::Watched;

use crate::constants::WATCH_CHECK_ENV;

/// What was used.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Watching {
    Textures,
    Streams,
    /// Shader programs and fetch shaders, kept with the bytes they were made from (S7d-2).
    Programs,
    /// A draw's index bytes (S7c-4).
    Indices,
    /// A draw's copied storage buffers (docs/waves/FLWIN-DRAW.md D1).
    Buffers,
}

/// How many kinds are counted.
const KINDS: usize = 5;

impl Watching {
    fn name(self) -> &'static str {
        match self {
            Self::Textures => "texture",
            Self::Streams => "stream",
            Self::Programs => "program",
            Self::Indices => "index",
            Self::Buffers => "buffer",
        }
    }
}

/// One kind's uses, by what the watch said and what was done or found.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WatchChecks {
    /// Memory couldn't say (an image without the write watch, or a failed report).
    pub unknown: u64,
    /// No earlier look to compare with: nothing kept of the range's length.
    pub first: u64,
    /// The watch said changed, and the compare found the same bytes, or different ones.
    pub changed_same: u64,
    pub changed_different: u64,
    /// Checking: the watch said unchanged and every byte matched, or the bytes differed.
    pub agreed: u64,
    pub disagreed: u64,
    /// Skipping: the watch said unchanged, so the kept bytes were used with no read.
    pub skipped: u64,
}

static COUNTS: [[AtomicU64; 7]; KINDS] = [const { [const { AtomicU64::new(0) }; 7] }; KINDS];

/// Disagreements named on stderr, of each kind; the rest are only counted.
const NAMED: u64 = 16;
const DISAGREED: usize = 5;
const SKIPPED: usize = 6;

/// Whether this run checks instead of skipping, read once.
pub(crate) fn checking() -> bool {
    static CHECKING: OnceLock<bool> = OnceLock::new();
    *CHECKING.get_or_init(|| std::env::var_os(WATCH_CHECK_ENV).is_some())
}

/// Whether a use may take its kept bytes without reading: the watch said unchanged, there are
/// kept bytes of the range's length (`kept`), and the run isn't checking.
pub(crate) fn skips(watched: &Watched, kept: bool, checking: bool) -> bool {
    watched.unchanged && kept && !checking
}

/// A use that was skipped.
pub(crate) fn note_skipped(kind: Watching) {
    COUNTS[kind as usize][SKIPPED].fetch_add(1, Ordering::Relaxed);
}

/// A use that was read and compared. `compared` is whether there were kept bytes of the
/// range's length to compare with, and `same` whether every byte matched them.
pub(crate) fn note(
    kind: Watching,
    (watched, compared, same): (&Watched, bool, bool),
    (address, count): (u64, u64),
) {
    let slot = slot(watched, compared, same);
    let before = COUNTS[kind as usize][slot].fetch_add(1, Ordering::Relaxed);
    if slot == DISAGREED && before < NAMED {
        eprintln!(
            "lift watch check: DISAGREEMENT: the {} at {address:#x}+{count:#x} was unchanged \
             by the write watch, but its bytes differ",
            kind.name()
        );
    }
}

/// Which count a read use goes to, in `WatchChecks`' order.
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

/// One kind's counts since the run started.
fn counts(kind: Watching) -> WatchChecks {
    let count = |slot: usize| COUNTS[kind as usize][slot].load(Ordering::Relaxed);
    WatchChecks {
        unknown: count(0),
        first: count(1),
        changed_same: count(2),
        changed_different: count(3),
        agreed: count(4),
        disagreed: count(DISAGREED),
        skipped: count(SKIPPED),
    }
}

/// The progress lines of every kind used so far.
pub fn watch_check_lines() -> String {
    [
        Watching::Textures,
        Watching::Streams,
        Watching::Programs,
        Watching::Indices,
        Watching::Buffers,
    ]
    .into_iter()
    .map(|kind| counts(kind).line(kind.name()))
    .chain([patched::lines()])
    .collect()
}

#[path = "watch_patched.rs"]
pub mod patched;

impl WatchChecks {
    /// The progress line for `name`s, or nothing before the first use.
    pub fn line(&self, name: &str) -> String {
        let unchanged = self.agreed + self.disagreed + self.skipped;
        let changed = self.changed_same + self.changed_different;
        let total = self.unknown + self.first + changed + unchanged;
        if total == 0 {
            return String::new();
        }
        format!(
            "lift progress watch check: {total} {name} uses; {} unknown, {} with nothing to \
             compare, changed {changed} (same bytes {}, different {}), unchanged {unchanged} \
             (skipped {}; checked: same bytes {}, different {} = disagreements)\n",
            self.unknown,
            self.first,
            self.changed_same,
            self.changed_different,
            self.skipped,
            self.agreed,
            self.disagreed,
        )
    }
}

#[cfg(test)]
#[path = "tests/watch_check.rs"]
mod tests;
