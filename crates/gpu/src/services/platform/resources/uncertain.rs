//! Synchronous callers hold temporary resources outside renderer retention. On an uncertain
//! submission, returning would unwind those owners while the GPU might still reference them.
use crate::constants::overlap as words;
use crate::model::Error;

pub(super) fn synchronous(result: Result<(), Error>, pending: bool) -> Result<(), Error> {
    if pending && let Err(error) = &result {
        eprintln!("{}: {error}", words::FATAL);
        std::process::exit(words::FATAL_EXIT);
    }
    result
}

#[cfg(test)]
#[path = "tests/overlap_uncertain.rs"]
mod tests;
