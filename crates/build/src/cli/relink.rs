//! The `relink` verb (docs/03), in nxrs-build's form: `relink --outdir <dir> [-o <name>]
//! [--priority below|normal] [--machine]`. With `-o`, the build is `<dir>\<name>.exe` and
//! `<dir>\<name>_data`. Without it, `<dir>` is the package itself (a developer build).

use std::path::{Path, PathBuf};

use crate::constants::{out, play, relink as messages, words};
use crate::lift::Options;
use crate::lift::relink::{Request, relink};

#[derive(Debug, Default, PartialEq, Eq)]
struct Arguments {
    outdir: String,
    name: Option<String>,
    machine: bool,
    normal: bool,
}

pub fn run(arguments: &[String]) -> i32 {
    let request = match parse(arguments) {
        Ok(request) => request,
        Err(reason) => {
            eprintln!("{}: {reason}", words::PROGRAM);
            eprint!("{}", words::USAGE);
            return out::EXIT_BAD_ARGUMENTS;
        }
    };
    match host(&request) {
        Ok(output) => {
            if request.machine {
                println!("{}\t{}\t{output}", words::RESULT, words::RESULT_OK);
            }
            out::EXIT_OK
        }
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            if request.machine {
                let reason = error.replace(['\r', '\n'], " ");
                println!("{}\t{}\t{reason}", words::RESULT, words::RESULT_ERROR);
            }
            out::EXIT_FAILED
        }
    }
}

fn parse(arguments: &[String]) -> Result<Arguments, String> {
    let mut parsed = Arguments::default();
    let mut rest = arguments.iter();
    while let Some(flag) = rest.next() {
        if flag == "--machine" {
            parsed.machine = true;
            continue;
        }
        let value = rest.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match (flag.as_str(), value.as_str()) {
            ("--outdir", _) => parsed.outdir.clone_from(value),
            ("-o", _) => parsed.name = Some(value.clone()),
            ("--priority", "below") => parsed.normal = false,
            ("--priority", "normal") => parsed.normal = true,
            _ => return Err(format!("unknown option {flag} {value}")),
        }
    }
    if parsed.outdir.is_empty() {
        return Err(messages::NEEDS_OUTDIR.to_owned());
    }
    Ok(parsed)
}

/// Relinks the build; gives what a build's result names (the player, or the package).
fn host(request: &Arguments) -> Result<String, String> {
    let outdir = Path::new(&request.outdir);
    let (package, player): (PathBuf, Option<PathBuf>) = match &request.name {
        Some(name) => (
            outdir.join(format!("{name}{}", play::DATA_SUFFIX)),
            Some(outdir.join(format!("{name}.exe"))),
        ),
        None => (outdir.to_path_buf(), None),
    };
    let me = std::env::current_exe().map_err(|error| error.to_string())?;
    // compiles only a chunk whose header items changed (W-ABI), with every core like a build
    let options = Options {
        jobs: std::thread::available_parallelism().map_or(1, usize::from),
        below_normal: !request.normal,
    };
    let linked = relink(
        &Request {
            name: request.name.as_deref().unwrap_or(&request.outdir),
            package: &package,
            player: player.as_deref(),
            host: &me,
        },
        options,
    )
    .map_err(|error| error.to_string())?;
    match linked.linked {
        Some(objects) => {
            println!("{} {objects}", messages::IMAGE_LINKED);
            println!("{} {}", messages::COMPILED, linked.compiled);
            if linked.parts {
                println!("{}", messages::PARTS_LINKED);
            }
        }
        None => println!("{}", messages::IMAGE_KEPT),
    }
    println!("{} {}", messages::HOST_REPLACED, me.display());
    let output = player.unwrap_or(package).display().to_string();
    println!("{} {output}", words::LABEL_OUTPUT);
    Ok(output)
}
