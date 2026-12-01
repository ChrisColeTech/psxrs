//! The arguments of the verbs that run a package (`play`, `lift-run`): the package, and switches
//! in any order. They are arguments, not environment variables, so that a misspelt one, or a
//! psxrs-build from before it, is a bad invocation (exit 2) and never a normal run.

use crate::constants::play;

#[derive(Debug, Default, Eq, PartialEq)]
pub struct RunArgs {
    pub package: String,
    /// `--silent-audio`: no audio device is opened.
    pub silent_audio: bool,
}

/// None: not a valid invocation.
pub fn parse(arguments: &[String]) -> Option<RunArgs> {
    let mut package = None;
    let mut silent_audio = false;
    for argument in arguments {
        match argument.as_str() {
            play::SILENT_AUDIO if !silent_audio => silent_audio = true,
            flag if flag.starts_with("--") => return None,
            value if package.is_none() => package = Some(value.to_owned()),
            _ => return None,
        }
    }
    Some(RunArgs {
        package: package?,
        silent_audio,
    })
}

#[cfg(test)]
#[path = "tests/run_args.rs"]
mod tests;
