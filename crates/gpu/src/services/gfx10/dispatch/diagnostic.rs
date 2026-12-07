//! What each program a draw or dispatch reaches did, one line the first time (and again if its
//! verdict changes): `gfx10 dispatch program at <address> (hash <hash>): ran` or `: refused:
//! <reason>`. The log then lists every program a run reaches, not only the first refusal. A
//! refused program says again how many times it was met at 2, 4, 8 ... and the totals of all
//! of them are listed every `TOTALS_EVERY` judged commands.
//!
//! **Diagnostic skip, never for play.** With `PSXRS_DIAG_SKIP_REFUSED_DISPATCHES` set, a draw or
//! dispatch the device refuses by name (`Unsupported`, `Shader` or `Request`) is logged as
//! `SKIPPED` and treated as a no-op, so one run reports every refusal ahead of it. What it
//! would have drawn or written is not: **the picture, the frame times and anything else the run
//! shows are not valid**, and no claim about them may rest on it. Once one has been skipped, a
//! later failure that is only its consequence (a target nothing drew, memory a target holds)
//! is logged as `CONSEQUENCE` and skipped too. Any other error (a device or guest-memory error)
//! still stops.

pub(in crate::services::gfx10) mod skipped_waits;
pub(super) mod unordered;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use super::program::named;
use super::run_checked;
use crate::model::Error;
use crate::services::gfx10::{Outside, State};

/// The environment variable that turns the skip on.
pub(super) const SKIP: &str = "PSXRS_DIAG_SKIP_REFUSED_DISPATCHES";
/// Judged commands between two lists of every skipped program's count.
const TOTALS_EVERY: u64 = 5000;
/// What a failure that only follows from an earlier skip says.
const CONSEQUENCES: [&str; 2] = [
    "no render target at",
    "whose memory does not hold what was drawn",
];

/// The verdicts printed so far, how often each came, and whether a refusal is skipped.
pub(in crate::services::gfx10) struct Verdicts {
    counts: HashMap<String, (u64, bool)>,
    skip: bool,
    skipped_any: bool,
    judged: u64,
}

impl Verdicts {
    pub fn new(skip: bool) -> Self {
        Self {
            counts: HashMap::new(),
            skip,
            skipped_any: false,
            judged: 0,
        }
    }

    /// The result the command of program `name` (of `kind`, "draw" or "dispatch") has, and the
    /// lines to print for it.
    pub fn judge(
        &mut self,
        (kind, name): (&str, &str),
        result: Result<(), Error>,
    ) -> (Result<(), Error>, Vec<String>) {
        let (verdict, skipped) = match &result {
            Ok(()) => ("ran".to_owned(), None),
            Err(error) => {
                let text = error.to_string();
                // A read of a target's memory is a refusal of the memory it names.
                let drawn = matches!(error, Error::Guest(it) if it.contains(CONSEQUENCES[1]));
                let refusal = drawn
                    || matches!(
                        error,
                        Error::Unsupported(_) | Error::Shader(_) | Error::Request(_)
                    );
                let driver = matches!(error, Error::Driver(_));
                // Only after a skip can a failure be its consequence.
                let follows = self.skipped_any && CONSEQUENCES.iter().any(|it| text.contains(it));
                let label = match (refusal || driver && follows, follows) {
                    (true, true) => Some("CONSEQUENCE"),
                    (true, false) => Some("SKIPPED"),
                    (false, _) => None,
                };
                (format!("refused: {text}"), label.filter(|_| self.skip))
            }
        };
        let tag = skipped.map_or(String::new(), |label| format!(" [{label}]"));
        let key = format!("{kind} program {name}: {verdict}{tag}");
        let entry = self
            .counts
            .entry(key.clone())
            .or_insert((0, skipped.is_some()));
        entry.0 += 1;
        let met = entry.0;
        let mut lines = Vec::new();
        match (met, skipped) {
            (1, Some(label)) => lines.push(format!(
                "gfx10 {kind} program {name}: {label} (diagnostic, not run) {verdict}"
            )),
            (1, None) => lines.push(format!("gfx10 {key}")),
            (met, _) if met.is_power_of_two() && !verdict.starts_with("ran") => {
                lines.push(format!(
                    "gfx10 {kind} program {name}: met {met} times: {verdict}"
                ));
            }
            _ => {}
        }
        self.judged += 1;
        if self.judged.is_multiple_of(TOTALS_EVERY) && self.skipped_any {
            lines.extend(self.totals());
        }
        self.skipped_any |= skipped == Some("SKIPPED");
        (if skipped.is_some() { Ok(()) } else { result }, lines)
    }

    /// Every skipped program's count so far, most met first.
    pub fn totals(&self) -> Vec<String> {
        let mut skipped: Vec<_> = self.counts.iter().filter(|it| it.1.1).collect();
        skipped.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
        let head = format!("gfx10 diagnostic totals after {} commands:", self.judged);
        let rows = skipped
            .iter()
            .map(|(key, (met, _))| format!("  {met} x gfx10 {key}"));
        std::iter::once(head).chain(rows).collect()
    }
}

/// The run's verdicts, shared by every queue thread.
pub(in crate::services::gfx10) fn judged(
    (kind, name): (&str, &str),
    detail: impl FnOnce() -> String,
    result: Result<(), Error>,
) -> Result<(), Error> {
    static VERDICTS: OnceLock<Mutex<Verdicts>> = OnceLock::new();
    let verdicts =
        VERDICTS.get_or_init(|| Mutex::new(Verdicts::new(std::env::var_os(SKIP).is_some())));
    let Ok(mut verdicts) = verdicts.lock() else {
        return result;
    };
    let (result, lines) = verdicts.judge((kind, name), result);
    // The waits' flag is the run's, so only the run's verdicts set it (not a test's).
    if verdicts.skipped_any {
        skipped_waits::SKIPPED_ANY.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let refusals = lines.iter().any(|line| refusal_line(line));
    let tail = if refusals { detail() } else { String::new() };
    for line in lines {
        match refusal_line(&line) {
            true => eprintln!("{line} [{tail}; {}]", position()),
            false => eprintln!("{line}"),
        }
    }
    result
}

/// Whether `line` is a program's refusal line, which the whole of its context follows.
fn refusal_line(line: &str) -> bool {
    let program = line.starts_with("gfx10 draw program") || line.starts_with("gfx10 dispatch");
    program && line.contains("refused")
}

thread_local! {
    static AT: std::cell::Cell<(u64, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// The queue thread is at word `offset` of the buffer at `address`.
pub(in crate::services::gfx10) fn at(address: u64, offset: usize) {
    AT.set((address, offset));
}

/// Where the queue thread's current packet is.
fn position() -> String {
    let (address, offset) = AT.get();
    format!("PM4 word {offset} of the buffer at {address:#x}")
}

/// Runs one dispatch, and says what its program did.
pub(in crate::services::gfx10) fn run(
    outside: Outside<'_>,
    state: &State,
    size: [u32; 3],
    initiator: u32,
) -> Result<(), Error> {
    let name = named(state);
    judged(
        ("dispatch", &name),
        || format!("dispatch {size:?}, initiator {initiator:#x}"),
        run_checked(outside, state, size, initiator),
    )
}

#[cfg(test)]
#[path = "tests/diagnostic.rs"]
mod tests;
