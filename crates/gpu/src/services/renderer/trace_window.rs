//! **Diagnostic, never for play.** With `PSXRS_DIAG_AT=<seconds>:<draws>`, the draw trace
//! prints nothing until that many seconds after the run's first draw, then prints `draws`
//! draws and is quiet again; the pass dump's `first` and `last` count from the first draw of
//! that window. A scene minutes into a run can then be traced and dumped without the minutes
//! before it, whose draw numbers differ from run to run.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::constants::draw_trace::TRACE_AT_ENV;

struct Window {
    began: Instant,
    after: Duration,
    draws: u64,
}

/// The number of the window's first draw; 0 until the window opens.
static FIRST: AtomicU64 = AtomicU64::new(0);
/// The number of the last draw numbered.
static LAST: AtomicU64 = AtomicU64::new(0);

fn window() -> Option<&'static Window> {
    static ASKED: OnceLock<Option<Window>> = OnceLock::new();
    let parsed = ASKED.get_or_init(|| {
        let setting = std::env::var(TRACE_AT_ENV).ok()?;
        let (after, draws) = setting.split_once(':')?;
        Some(Window {
            began: Instant::now(),
            after: Duration::from_secs_f64(after.parse().ok()?),
            draws: draws.parse().ok()?,
        })
    });
    parsed.as_ref()
}

/// The draw's number, from 1, across the run. The window opens at the first draw numbered
/// after its time.
pub(super) fn number() -> u64 {
    let number = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    if let Some(window) = window()
        && FIRST.load(Ordering::Relaxed) == 0
        && window.began.elapsed() >= window.after
    {
        FIRST.store(number, Ordering::Relaxed);
        eprintln!("draw trace window opens at draw {number}");
    }
    number
}

/// Where `number` is in the window, from 0: the number itself when no window was asked for,
/// nothing before the window opens.
pub(crate) fn within(number: u64) -> Option<u64> {
    if window().is_none() {
        return Some(number);
    }
    match FIRST.load(Ordering::Relaxed) {
        0 => None,
        first => number.checked_sub(first),
    }
}

/// Whether a trace line is printed now: always with no window, else while the window's draws
/// are being numbered.
pub(super) fn open() -> bool {
    let Some(window) = window() else {
        return true;
    };
    let last = LAST.load(Ordering::Relaxed);
    within(last).is_some_and(|at| at < window.draws)
}
