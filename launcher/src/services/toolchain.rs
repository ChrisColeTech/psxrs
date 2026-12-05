//! psxrs-build (docs/03): where it is, what its `doctor` says, whether it can relink.
//!
//! No contract number is read or asked for (docs/03): the launcher and psxrs-build ship together.
//! psxrs-build found is ready to build; `doctor` says what else is missing.

use super::data_dir::{app_dir, env};
use super::files::{is_dir, is_file};
use super::run::run_captured;
use crate::constants::{engine as e, timing, words_build as wb, words_settings as w};
use crate::model::args::{CONTRACT, DOCTOR, RELINK};
use crate::model::doctor::{self, Doctor};
use crate::model::fill::fill;
use crate::model::path_text::{absolute, join, native};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Toolchain {
    /// psxrs-build's path; empty when it was not found
    pub path: String,
    /// its `doctor`'s answer; None while not found or not asked yet
    pub doctor: Option<Doctor>,
    /// its `contract` lists the `relink` verb (Relink host)
    pub relinks: bool,
}

/// A file, or the program `name` inside a folder; empty when neither.
pub fn resolve(path: &str, name: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let p = absolute(path);
    if is_dir(&p) {
        let inside = join(&p, &format!("{name}{}", e::EXECUTABLE_SUFFIX));
        return if is_file(&inside) {
            inside
        } else {
            String::new()
        };
    }
    if is_file(&p) { p } else { String::new() }
}

/// `PSXRS_BUILD` (a file or its folder), else the one chosen in Settings or with `--psxrs-build`,
/// else the psxrs-build beside the launcher (a release's `dist/psxrs`); empty when none is there.
pub fn find(chosen: &str) -> String {
    find_in(&env(e::ENV_PSXRS_BUILD), chosen, &app_dir())
}

/// The search itself: `env` (the variable's value), then `chosen`, then `beside`; each a file or a
/// folder that holds psxrs-build.
pub fn find_in(env: &str, chosen: &str, beside: &str) -> String {
    [env, chosen, beside]
        .iter()
        .map(|c| resolve(c, e::PSXRS_BUILD_NAME))
        .find(|p| !p.is_empty())
        .unwrap_or_default()
}

/// Found, then asked `doctor` (at most `limit`: whether it runs, and what it checks) and, when
/// that answered, `contract` (whether it can relink, which nothing but Relink host depends on).
pub fn check(chosen: &str, limit: Duration) -> Toolchain {
    let path = find(chosen);
    if path.is_empty() {
        return Toolchain::default();
    }
    let (doctor, relinks) = match run_captured(&path, &[DOCTOR.into()], &[], limit) {
        Some((code, out)) => (doctor::parse(&out, code), lists_relink(&path)),
        None => {
            let silent = fill(w::PSXRS_SILENT, &[&limit.as_secs().to_string()]);
            (Doctor::failed_to_run(&silent), false)
        }
    };
    Toolchain {
        path,
        doctor: Some(doctor),
        relinks,
    }
}

/// A psxrs-build from before the verb has no such line (or no `contract`).
fn lists_relink(path: &str) -> bool {
    let limit = Duration::from_millis(timing::PSXRS_CONTRACT_MS);
    run_captured(path, &[CONTRACT.into()], &[], limit).is_some_and(|(code, out)| {
        let mut verbs = out.lines().map(|l| l.split_whitespace().next());
        code == 0 && verbs.any(|verb| verb == Some(RELINK))
    })
}

impl Toolchain {
    pub fn found(&self) -> bool {
        !self.path.is_empty()
    }
    pub fn can_build(&self) -> bool {
        self.found()
    }
    /// Why nothing can build; empty when it can (psxrs-build was found).
    pub fn problem(&self) -> String {
        if self.found() {
            String::new()
        } else {
            wb::NOT_FOUND.into()
        }
    }
    /// Settings > Engine > Status: where it is, whether it runs, its checks.
    pub fn status(&self) -> String {
        if !self.found() {
            return wb::NOT_FOUND.into();
        }
        let p = native(&self.path);
        match &self.doctor {
            None => fill(w::PSXRS_CHECKING, &[&p]),
            Some(d) if !d.error.is_empty() => fill(w::PSXRS_NOT_RUNNING, &[&p, &d.error]),
            // it started and answered, but has no doctor: a psxrs-build from before docs/03
            Some(d) if d.checks.is_empty() => fill(w::PSXRS_NO_DOCTOR, &[&p]),
            Some(d) if d.ok() => fill(w::PSXRS_READY, &[&p]),
            Some(d) => {
                let failed = d.checks.iter().find(|c| !c.ok).map_or("", |c| &c.text);
                fill(w::PSXRS_FAILED, &[&p, failed])
            }
        }
    }
}
