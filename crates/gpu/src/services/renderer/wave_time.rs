//! **Diagnostic, opt-in.** With `PSXRS_DIAG_WAVE_TIME` set to the least dispatch time printed
//! in milliseconds (0 prints every one), each wave-model dispatch prints where the host's time
//! went: the page table's sync, the pipeline and descriptors, the guest reads and image uploads,
//! the recorded submit with the device's own time, and a stored image's write-back. It names
//! the dominant cost of a loading run (docs/waves/M7.md §19) without changing what runs.

use std::time::{Duration, Instant};

/// The environment variable.
const TIME: &str = "PSXRS_DIAG_WAVE_TIME";

/// **Diagnostic** (docs/waves/D2.md): with `PSXRS_DIAG_WAVE_ALONE` set (not `0`), every
/// wave-model dispatch is sent and waited for alone, never put off into a batch, so its own
/// device time is measured and printed per program. It costs a host wait per dispatch.
pub(crate) fn alone() -> bool {
    use std::sync::OnceLock;
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_WAVE_ALONE").is_ok_and(|it| it != "0"))
}

fn threshold() -> Option<u64> {
    std::env::var(TIME).ok().map(|it| it.parse().unwrap_or(0))
}

/// Whether a dispatch of `time` prints.
fn over(time: Duration) -> bool {
    threshold().is_none_or(|least| time.as_secs_f64() * 1e3 >= least as f64)
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1e3
}

/// Names the guest program a module key runs, once per key, so a dispatch's line can be
/// matched with its dumps (`PSXRS_DIAG_COMPUTE_DUMP`, `PSXRS_DIAG_SHADER_SPIRV`).
pub(crate) fn named(key: u64, program: u64) {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
    if threshold().is_none() {
        return;
    }
    let seen = SEEN.get_or_init(|| Mutex::new(HashSet::new()));
    if seen.lock().is_ok_and(|mut seen| seen.insert(key)) {
        eprintln!("diag wave {key:016x} runs program {program:016x}");
    }
}

/// Which phase a `Timeline` marks, in the order a dispatch runs them.
#[derive(Clone, Copy)]
pub(crate) enum Phase {
    Synced,
    SetUp,
    Bound,
    Submitted,
    Waited,
    Written,
}

impl Phase {
    const ALL: [Self; 6] = [
        Self::Synced,
        Self::SetUp,
        Self::Bound,
        Self::Submitted,
        Self::Waited,
        Self::Written,
    ];
    const NAMES: [&'static str; 6] = ["sync", "setup", "bound", "record", "wait", "write"];
}

/// One dispatch's phases, filled as it runs. Nothing is kept or printed unless the variable is
/// set; a phase not reached reads as the one before it.
pub(crate) struct Timeline {
    started: Instant,
    key: u64,
    groups: [u32; 3],
    images: usize,
    on: bool,
    marks: [Option<Duration>; 6],
}

impl Timeline {
    pub(crate) fn new(key: u64, groups: [u32; 3], images: usize) -> Self {
        if threshold().is_some() {
            eprintln!("diag wave begin {key:016x} groups {groups:?} images {images}");
        }
        Self {
            started: Instant::now(),
            key,
            groups,
            images,
            on: std::env::var_os(TIME).is_some(),
            marks: [None; 6],
        }
    }

    pub(crate) fn mark(&mut self, phase: Phase) {
        if self.on {
            self.marks[phase as usize] = Some(self.started.elapsed());
        }
    }

    /// The runner's own split: the page table, the descriptors, and the recorded submit (with
    /// the device's time, when its queue measures it).
    pub(crate) fn runner(&self, gpu: Option<Duration>) {
        if !self.on {
            return;
        }
        let at = |phase: Phase| self.marks[phase as usize].unwrap_or_default();
        let (sync, set_up, submit) = (at(Phase::Synced), at(Phase::SetUp), at(Phase::Submitted));
        if !over(submit) {
            return;
        }
        let gpu = match gpu {
            Some(gpu) => format!("{:.2} ms", millis(gpu)),
            None => "unmeasured".to_owned(),
        };
        let key = self.key;
        eprintln!(
            "diag wave {key:016x} runner sync {:.2} ms setup {:.2} ms submit {:.2} ms gpu {gpu}",
            millis(sync),
            millis(set_up - sync),
            millis(submit - set_up)
        );
    }

    /// Prints each phase since the one before it, then the whole dispatch.
    pub(crate) fn finish(mut self, end: Phase) {
        self.mark(end);
        let total = self.started.elapsed();
        if !self.on || !over(total) {
            return;
        }
        let mut previous = Duration::ZERO;
        let mut parts = String::new();
        for (phase, name) in Phase::ALL.iter().zip(Phase::NAMES) {
            let at = self.marks[*phase as usize].unwrap_or(previous);
            parts.push_str(&format!("{name} {:.2} ms ", millis(at - previous)));
            previous = at;
        }
        let (key, groups, images) = (self.key, self.groups, self.images);
        eprintln!("diag wave {key:016x} groups {groups:?} images {images} {parts}");
    }
}
