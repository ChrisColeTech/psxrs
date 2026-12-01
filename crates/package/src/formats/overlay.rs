//! A patch over its application: which package of a folder is a patch's base, and how two
//! packages' file sets merge. A patch (`param.sfo` CATEGORY `gp...`) holds only what it changes
//! (often just `eboot.bin`); everything else is the application's (`gd...`, same title id). The
//! patch's files win by path.

use crate::constants::cnt_ids::{CATEGORY_APPLICATION, CATEGORY_PATCH};

/// What decides a package's role: read from its own `param.sfo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub title_id: String,
    pub category: String,
    pub version: String,
}

impl Identity {
    pub fn is_patch(&self) -> bool {
        self.category.starts_with(CATEGORY_PATCH)
    }

    pub fn is_application(&self) -> bool {
        self.category.starts_with(CATEGORY_APPLICATION)
    }
}

/// The index of `patch`'s base among `candidates`: an application with the patch's title id; of
/// several, the greatest version, then the first listed.
pub fn base(patch: &Identity, candidates: &[Identity]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (index, candidate) in candidates.iter().enumerate() {
        if !candidate.is_application() || candidate.title_id != patch.title_id {
            continue;
        }
        if best.is_none_or(|held| candidate.version > candidates[held].version) {
            best = Some(index);
        }
    }
    best
}

/// `upper`'s items, then every item of `lower` whose path `upper` does not hold.
pub fn merge<T>(upper: Vec<T>, lower: Vec<T>, path: impl Fn(&T) -> &str) -> Vec<T> {
    let mut merged = upper;
    let held = merged.len();
    for item in lower {
        if !merged[..held].iter().any(|kept| path(kept) == path(&item)) {
            merged.push(item);
        }
    }
    merged
}
