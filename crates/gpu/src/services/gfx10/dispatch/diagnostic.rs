//! What each dispatch program reaches, one line the first time (and again if its verdict
//! changes): `gfx10 dispatch program at <address> (hash <hash>): ran` or `: refused: <reason>`.
//! The log then lists every program a run reaches, not only the first refusal.
//!
//! **Diagnostic skip, never for play.** With `PSXRS_DIAG_SKIP_REFUSED_DISPATCHES` set, a
//! dispatch the device refuses by name (`Error::Unsupported`) is logged as `SKIPPED` and treated
//! as a no-op, so one run reports every refusal ahead of it. What the skipped dispatch would
//! have written is not written: **the picture, the frame times and anything else the run shows
//! are not valid**, and no claim about them may rest on it. Errors that are not refusals (a
//! device or guest-memory error) still stop.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use super::program::named;
use super::run_checked;
use crate::model::Error;
use crate::services::gfx10::{Outside, State};

/// The environment variable that turns the skip on.
pub(super) const SKIP: &str = "PSXRS_DIAG_SKIP_REFUSED_DISPATCHES";

/// The verdicts already printed, and whether a refusal is skipped.
pub(super) struct Verdicts {
    seen: HashSet<String>,
    skip: bool,
}

impl Verdicts {
    pub fn new(skip: bool) -> Self {
        Self {
            seen: HashSet::new(),
            skip,
        }
    }

    /// The result the dispatch of program `name` has, and the line to print for it when it is
    /// new.
    pub fn judge(
        &mut self,
        name: &str,
        result: Result<(), Error>,
    ) -> (Result<(), Error>, Option<String>) {
        let verdict = match &result {
            Ok(()) => "ran".to_owned(),
            Err(error) => format!("refused: {error}"),
        };
        let skipped = matches!(&result, Err(Error::Unsupported(_))) && self.skip;
        let line = self
            .seen
            .insert(format!("{name} {verdict}"))
            .then(|| match skipped {
                true => format!(
                    "gfx10 dispatch program {name}: SKIPPED (diagnostic, not run) {verdict}"
                ),
                false => format!("gfx10 dispatch program {name}: {verdict}"),
            });
        (if skipped { Ok(()) } else { result }, line)
    }
}

/// Runs one dispatch, and says what its program did the first time it did it.
pub(in crate::services::gfx10) fn run(
    outside: Outside<'_>,
    state: &State,
    size: [u32; 3],
    initiator: u32,
) -> Result<(), Error> {
    static VERDICTS: OnceLock<Mutex<Verdicts>> = OnceLock::new();
    let verdicts =
        VERDICTS.get_or_init(|| Mutex::new(Verdicts::new(std::env::var_os(SKIP).is_some())));
    let name = named(state);
    let result = run_checked(outside, state, size, initiator);
    let Ok(mut verdicts) = verdicts.lock() else {
        return result;
    };
    let (result, line) = verdicts.judge(&name, result);
    if let Some(line) = line {
        eprintln!("{line}");
    }
    result
}

#[cfg(test)]
#[path = "tests/diagnostic.rs"]
mod tests;
