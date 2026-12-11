//! A patch over its application: which package of a folder is a patch's base, and how two
//! packages' file sets merge. A patch (`param.sfo` CATEGORY `gp...`) holds only what it changes
//! (often just `eboot.bin`); everything else is the application's (`gd...`, same title id). The
//! patch's files win by path.

use std::collections::BTreeSet;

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

/// The index of `application`'s patch among `candidates`: a patch with the application's title id;
/// of several, the greatest version, then the first listed.
pub fn patch(application: &Identity, candidates: &[Identity]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (index, candidate) in candidates.iter().enumerate() {
        if !candidate.is_patch() || candidate.title_id != application.title_id {
            continue;
        }
        if best.is_none_or(|held| candidate.version > candidates[held].version) {
            best = Some(index);
        }
    }
    best
}

/// The paths of the next layer down that no layer above it holds (`held`), in path order. Then
/// `held` has them too. A path is hidden whatever its file is: a file that is no module in a
/// patch hides the application's module there.
pub fn uncovered(held: &mut BTreeSet<String>, mut layer: Vec<String>) -> Vec<String> {
    layer.retain(|path| !held.contains(path));
    layer.sort();
    held.extend(layer.iter().cloned());
    layer
}
