//! Keep the window alive while presentation detaches.

use crate::constants::window as words;
use std::time::Duration;

pub(super) fn wait(
    mut ready: impl FnMut() -> Result<bool, String>,
    elapsed: impl Fn() -> Duration,
    mut pump: impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    while !ready()? {
        if elapsed() >= Duration::from_secs(words::CLOSE_SECONDS) {
            return Err(words::CLOSE_TIMEOUT.into());
        }
        pump()?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "close_tests.rs"]
mod tests;
