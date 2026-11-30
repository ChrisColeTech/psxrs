//! The verbs, their arguments and their exit codes (docs/03 is written fully at X10).

mod bringup;
mod build;
mod census;
mod info;
mod lift_run;
mod list;
mod native_relink;
mod show;

use crate::constants::{out, words};

/// Runs one verb and returns the process exit code: 0 ok, 1 failed, 2 bad arguments.
pub fn run(arguments: &[String]) -> i32 {
    let Some(verb) = arguments.first() else {
        eprint!("{}", words::USAGE);
        return out::EXIT_BAD_ARGUMENTS;
    };
    match verb.as_str() {
        "build" => build::run(&arguments[1..]),
        "native-relink" => {
            if arguments.len() != 3 {
                eprint!("{}", words::USAGE);
                return out::EXIT_BAD_ARGUMENTS;
            }
            native_relink::run(&arguments[1], &arguments[2])
        }
        "lift-run" => {
            if arguments.len() != 2 {
                eprint!("{}", words::USAGE);
                return out::EXIT_BAD_ARGUMENTS;
            }
            lift_run::run(&arguments[1])
        }
        "info" | "list" | "show" | "census" | "bringup" => {
            if arguments.len() != 2 {
                eprint!("{}", words::USAGE);
                return out::EXIT_BAD_ARGUMENTS;
            }
            match verb.as_str() {
                "info" => info::run(&arguments[1]),
                "list" => list::run(&arguments[1]),
                "show" => show::run(&arguments[1]),
                "census" => census::run(&arguments[1]),
                "bringup" => bringup::run(&arguments[1]),
                _ => refuse(verb),
            }
        }
        "contract" => refuse(verb),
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
