//! The verbs, their arguments and their exit codes (docs/03 is written fully at X10).

use crate::constants::{out, words};

/// Runs one verb and returns the process exit code: 0 ok, 1 failed, 2 bad arguments.
pub fn run(arguments: &[String]) -> i32 {
    let Some(verb) = arguments.first() else {
        eprint!("{}", words::USAGE);
        return out::EXIT_BAD_ARGUMENTS;
    };
    match verb.as_str() {
        "info" | "show" | "list" | "contract" => {
            if (verb == "info" || verb == "show") && arguments.len() != 2 {
                eprint!("{}", words::USAGE);
                return out::EXIT_BAD_ARGUMENTS;
            }
            eprintln!(
                "{}: verb '{}' {}",
                words::PROGRAM,
                verb,
                words::VERB_NOT_IN_THIS_BUILD
            );
            out::EXIT_FAILED
        }
        other => {
            eprintln!("{}: {} {}", words::PROGRAM, words::UNKNOWN_VERB, other);
            eprint!("{}", words::USAGE);
            out::EXIT_BAD_ARGUMENTS
        }
    }
}
