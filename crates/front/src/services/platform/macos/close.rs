//! Keep the window alive through panel, presentation and runtime shutdown.

use crate::constants::window as words;
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Failure {
    Deadline,
    Other(String),
}

impl Failure {
    pub(super) fn line(&self, waiting_on: &str) -> String {
        match self {
            Self::Deadline => format!("fatal: {}; waiting on {waiting_on}", words::CLOSE_TIMEOUT),
            Self::Other(error) => format!("{}: {error}", words::CLOSE_FAILED),
        }
    }
}

pub(super) fn wait(
    mut ready: impl FnMut() -> Result<bool, String>,
    elapsed: impl Fn() -> Duration,
    mut pump: impl FnMut() -> Result<(), String>,
) -> Result<(), Failure> {
    while !ready().map_err(Failure::Other)? {
        if elapsed() >= Duration::from_secs(words::CLOSE_SECONDS) {
            return Err(Failure::Deadline);
        }
        pump().map_err(Failure::Other)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "close_tests.rs"]
mod tests;
