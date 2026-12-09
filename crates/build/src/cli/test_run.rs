//! `--test-run <folder>`: what this program shares between runs, for `front::TestRun` to keep the
//! folder apart from, and the variables that would lead a test run's files out of it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use front::{Shared, TestRun};

use super::run_args::RunArgs;
use crate::constants::play;

/// The test run `arguments` ask for, None when they ask for a normal one. A refusal comes
/// before anything is written, opened or started.
pub fn open(arguments: &RunArgs) -> Result<Option<Arc<TestRun>>, String> {
    let Some(folder) = &arguments.test_run else {
        return Ok(None);
    };
    front::prepare_test_run()?;
    let package = Path::new(&arguments.package);
    let source = super::lift_run::read_manifest(package)?.source;
    let run = take(
        Path::new(folder),
        arguments.silent_audio,
        package,
        &source,
        |name| std::env::var_os(name),
    )?;
    Ok(Some(Arc::new(run)))
}

/// `open` for a package built from `source`, with the environment given.
fn take(
    folder: &Path,
    silent: bool,
    package: &Path,
    source: &str,
    variable: impl Fn(&str) -> Option<OsString>,
) -> Result<TestRun, String> {
    let set = |name: &str| variable(name).filter(|value| !value.is_empty());
    if let Some(name) = play::PLACE_ENVS
        .into_iter()
        .find(|name| set(name).is_some())
    {
        return Err(format!("{} {name}", play::ENV_REFUSED));
    }
    let package = std::path::absolute(package).map_err(|error| error.to_string())?;
    // a player keeps its settings and logs beside its package
    let beside = [package.parent().unwrap_or(&package).to_path_buf()];
    // The shared saves, from the user's local application data (`families::local_place`:
    // `%LOCALAPPDATA%` on Windows, `~/Library/Application Support` on macOS).
    let (variable, below) = super::lift_run::families::local_place();
    let local = set(variable).ok_or(play::NO_LOCAL_DATA)?;
    let saves = PathBuf::from(local)
        .join(below)
        .join(super::lift_run::families::SAVE_FOLDER[0]);
    let apart = [package, PathBuf::from(source), saves];
    let shared = Shared {
        beside: &beside,
        apart: &apart,
    };
    let run = TestRun::open(folder, silent, shared)?;
    for name in play::DUMP_ENVS {
        if let Some(dump) = set(name) {
            run.check(Path::new(&dump))
                .map_err(|error| format!("{} {name}: {error}", play::ENV_REFUSED))?;
        }
    }
    Ok(run)
}

/// What a silent run says about its sound, and why.
pub fn silent_line(test: bool) -> &'static str {
    match test {
        true => play::TEST_RUN_IS_SILENT,
        false => play::AUDIO_IS_SILENT,
    }
}

/// Why a run opens no audio device, or None when it opens the machine's: it was asked to be
/// silent (or is a test run), or the machine has no output device (ledger G49).
pub fn silence(silent_audio: bool, test: bool, device: bool) -> Option<&'static str> {
    match (silent_audio, device) {
        (true, _) => Some(silent_line(test)),
        (false, false) => Some(play::NO_AUDIO_DEVICE),
        (false, true) => None,
    }
}

#[cfg(test)]
#[path = "tests/test_run.rs"]
mod tests;
