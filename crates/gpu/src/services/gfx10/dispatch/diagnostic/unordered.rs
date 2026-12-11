//! A dispatch whose threads may store to one place (`DispatchInputs::unordered_stores`): the
//! console leaves their order open too, and the device leaves whichever thread ran last. One
//! line the first time each program is run, since the assumption (the title doesn't depend on
//! which wins, or stores equal values) belongs to the program.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

/// Prints the line for `name`'s dispatch, the first time only.
pub(in crate::services::gfx10) fn report(name: &str, unordered: bool) {
    if let Some(line) = unordered.then(|| note(name)).flatten() {
        eprintln!("{line}");
    }
}

/// The line to print for `name`'s dispatch, the first time only.
fn note(name: &str) -> Option<String> {
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(|| Mutex::new(HashSet::new()));
    let first = seen.lock().ok()?.insert(name.to_owned());
    first.then(|| {
        format!(
            "gfx10 dispatch program {name}: threads may store to one place; the console leaves \
             their order open too (assumed: the title doesn't depend on which one lands)"
        )
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_program_is_noted_once() {
        assert!(super::note("unordered test program").is_some());
        assert!(super::note("unordered test program").is_none());
    }
}
