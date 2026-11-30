//! `build`'s arguments: `<source> --outdir <dir> [--backend lift|native] [-o <name>] [--jobs N]
//! [--priority below|normal] [--machine]`, flags in any order after the source (docs/03; the old
//! `<source> --backend <b> --outdir <dir>` order is one of them). Refusals exit 2.

use crate::constants::{compile, words};

pub struct BuildArgs {
    pub source: String,
    pub outdir: String,
    pub backend: String,
    /// `-o`: the player's name, `<outdir>\<name>.exe` (lift only)
    pub name: Option<String>,
    /// `--machine`: end with one `@result` line
    pub machine: bool,
    pub options: crate::lift::Options,
}

/// Why the arguments are refused: a sentence, or None when only the usage applies.
pub type Refusal = Option<String>;

pub fn parse(arguments: &[String]) -> Result<BuildArgs, Refusal> {
    let Some((source, rest)) = arguments.split_first() else {
        return Err(None);
    };
    if source.starts_with('-') {
        return Err(None);
    }
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let mut jobs = match std::env::var(compile::JOBS_ENV) {
        Ok(value) => jobs_value(&value)?,
        Err(_) => cores,
    };
    let (mut outdir, mut backend, mut name) = (None, words::BACKEND_LIFT.to_owned(), None);
    let (mut below_normal, mut machine) = (true, false);
    let mut rest = rest.iter();
    while let Some(flag) = rest.next() {
        if flag == "--machine" {
            machine = true;
            continue;
        }
        let value = rest
            .next()
            .ok_or_else(|| Some(format!("{flag} needs a value")))?;
        match (flag.as_str(), value.as_str()) {
            ("--outdir", value) => outdir = Some(value.to_owned()),
            ("--backend", "lift" | "native") => backend = value.clone(),
            ("--backend", _) => return Err(None),
            ("-o", value) => name = Some(value.to_owned()),
            ("--jobs", value) => jobs = jobs_value(value)?,
            ("--priority", "below") => below_normal = true,
            ("--priority", "normal") => below_normal = false,
            (flag, value) => return Err(Some(format!("unknown option {flag} {value}"))),
        }
    }
    let outdir = outdir.ok_or(None)?;
    if name.is_some() && backend != words::BACKEND_LIFT {
        return Err(Some(words::NAME_NEEDS_LIFT.to_owned()));
    }
    Ok(BuildArgs {
        source: source.clone(),
        outdir,
        backend,
        name,
        machine,
        options: crate::lift::Options { jobs, below_normal },
    })
}

fn jobs_value(value: &str) -> Result<usize, Refusal> {
    match value.parse::<usize>() {
        Ok(jobs) if jobs >= 1 => Ok(jobs),
        _ => Err(Some(format!("{} (got {value:?})", words::BAD_JOBS))),
    }
}
