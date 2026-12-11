//! The verbs, their arguments and their exit codes (the launcher's: docs/03).

mod bringup;
mod build;
mod build_args;
#[cfg(target_os = "macos")]
mod bundle;
mod census;
mod doctor;
mod identity;
mod info;
pub(crate) mod lift_run;
mod list;
mod native_relink;
mod pad_route;
mod play;
mod relink;
mod run_args;
mod show;
mod test_run;

use crate::constants::{out, words};

/// Runs one verb and returns the process exit code: 0 ok, 1 failed, 2 bad arguments.
pub fn run(arguments: &[String]) -> i32 {
    let Some(verb) = arguments.first() else {
        eprint!("{}", words::USAGE);
        return out::EXIT_BAD_ARGUMENTS;
    };
    match verb.as_str() {
        "build" => build::run(&arguments[1..]),
        "relink" => relink::run(&arguments[1..]),
        "native-relink" => {
            if arguments.len() != 3 {
                eprint!("{}", words::USAGE);
                return out::EXIT_BAD_ARGUMENTS;
            }
            native_relink::run(&arguments[1], &arguments[2])
        }
        "lift-run" | "play" => {
            let run = match run_args::parse(&arguments[1..]) {
                Ok(run) => run,
                Err(reason) => {
                    if !reason.is_empty() {
                        eprintln!("{}: {reason}", words::PROGRAM);
                    }
                    eprint!("{}", words::USAGE);
                    return out::EXIT_BAD_ARGUMENTS;
                }
            };
            match verb.as_str() {
                "play" => play::run(&run),
                _ => lift_run::run(&run),
            }
        }
        "info" => info::run(&arguments[1..]),
        "doctor" if arguments.len() == 1 => doctor::run(),
        "identity" if arguments.len() == 1 => identity::run(),
        "contract" if arguments.len() == 1 => doctor::contract(),
        "list" | "show" | "census" | "bringup" => {
            if arguments.len() != 2 {
                eprint!("{}", words::USAGE);
                return out::EXIT_BAD_ARGUMENTS;
            }
            match verb.as_str() {
                "list" => list::run(&arguments[1]),
                "show" => show::run(&arguments[1]),
                "census" => census::run(&arguments[1]),
                "bringup" => bringup::run(&arguments[1]),
                _ => refuse(verb),
            }
        }
        other => {
            eprintln!("{}: {} {}", words::PROGRAM, words::UNKNOWN_VERB, other);
            eprint!("{}", words::USAGE);
            out::EXIT_BAD_ARGUMENTS
        }
    }
}

/// A verb that has not landed refuses by name and says why (docs/00, no fake features).
fn refuse(verb: &str) -> i32 {
    eprintln!(
        "{}: verb '{}' {}",
        words::PROGRAM,
        verb,
        words::VERB_NOT_IN_THIS_BUILD
    );
    out::EXIT_FAILED
}
