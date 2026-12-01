//! The window's sentence for a run that has ended: why, and where its log is.

use std::path::Path;

use crate::constants::play;

/// Where the run's output is.
pub fn details(log: &Path) -> String {
    fill(play::DETAILS, &log.display().to_string())
}

/// Where the run stopped, by its last error line, then `details`.
pub fn stop_text(success: bool, output: &str, details: &str) -> String {
    if success {
        return format!("{} {details}", play::ENDED);
    }
    let reason = output
        .lines()
        .rev()
        .find_map(|line| line.trim_end().strip_prefix(play::ERROR_PREFIX))
        .unwrap_or("lift-run exited without a reason");
    // `Unimplemented <library>:<nid>:<name>[: <detail>]` names the function the run stopped at
    let missing = reason
        .strip_prefix(play::STOPPED_AT)
        .and_then(|at| at.strip_prefix(play::UNIMPLEMENTED));
    let name = missing
        .and_then(|at| at.split(':').nth(2))
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let stop = match (name, missing) {
        (Some(name), Some(missing)) => fill(&fill(play::STOP_UNIMPLEMENTED, name), missing),
        _ => fill(play::STOP_OTHER, reason),
    };
    format!("{stop} {details}")
}

pub fn fill(template: &str, value: &str) -> String {
    template.replacen("{}", value, 1)
}

#[cfg(test)]
#[path = "tests/stop_text.rs"]
mod tests;
