//! The arguments of the verbs that run a package (`play`, `lift-run`): the package, and switches
//! in any order. They are arguments, not environment variables, so that a misspelt one, or a
//! psxrs-build from before it, is a bad invocation (exit 2) and never a normal run.

use crate::constants::play;

#[derive(Debug, Default, Eq, PartialEq)]
pub struct RunArgs {
    pub package: String,
    /// `--silent-audio`: no audio device is opened. A test run is silent without it.
    pub silent_audio: bool,
    /// `--test-run <folder>`: a run that leaves the owner alone (`cli::test_run`).
    pub test_run: Option<String>,
}

/// Err: not a valid invocation, and why when there is more to say than the usage.
pub fn parse(arguments: &[String]) -> Result<RunArgs, &'static str> {
    let (mut package, mut test_run) = (None, None);
    let (mut silent, mut sound) = (false, false);
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        match argument.as_str() {
            play::SILENT_AUDIO if !silent => silent = true,
            play::SOUND if !sound => sound = true,
            play::TEST_RUN if test_run.is_none() => {
                let folder = rest.next().filter(|folder| !folder.trim().is_empty());
                let folder = folder.filter(|folder| !folder.starts_with("--"));
                test_run = Some(folder.ok_or(play::TEST_RUN_NEEDS_FOLDER)?.clone());
            }
            flag if flag.starts_with("--") => return Err(""),
            value if package.is_none() => package = Some(value.to_owned()),
            _ => return Err(""),
        }
    }
    if sound && (silent || test_run.is_none()) {
        return Err(play::SOUND_IS_FOR_TEST_RUNS);
    }
    Ok(RunArgs {
        package: package.ok_or("")?,
        silent_audio: silent || (test_run.is_some() && !sound),
        test_run,
    })
}

#[cfg(test)]
#[path = "tests/run_args.rs"]
mod tests;
