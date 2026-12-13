//! Window close can be the last time we see a retained renderer. One terminal
//! outcome per host, even if the lock is busy or the output stream fails.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, TryLockError};
use std::time::Instant;

use super::DeviceRenderer;
use super::compute_codes::Codes;
use super::modules::Modules;
use super::sources::Trace;

pub(super) type Slot<'a> = &'a mut Option<Box<Trace>>;

fn slots<'a>(modules: &'a mut Modules, codes: &'a mut Codes) -> [Slot<'a>; 3] {
    let [draw, fetch] = modules.source_traces();
    [draw, fetch, codes.source_trace()]
}

fn maps(renderer: &mut DeviceRenderer) -> [Slot<'_>; 3] {
    slots(&mut renderer.modules, &mut renderer.compute.codes)
}

pub(in crate::services) struct SourceClose(Option<Arc<AtomicBool>>);

enum Report {
    Incomplete(&'static str),
    Complete([Box<Trace>; 3], (Instant, u128)),
}

impl SourceClose {
    pub(in crate::services) fn new(renderer: &mut DeviceRenderer) -> Self {
        Self::attach(maps(renderer))
    }

    fn attach(traces: [Slot<'_>; 3]) -> Self {
        let mut closed = None;
        for trace in traces.into_iter().flatten() {
            trace.closed = Some(Arc::clone(closed.get_or_insert_with(Arc::default)));
        }
        Self(closed)
    }

    pub(in crate::services) fn report(&self, renderer: &Mutex<DeviceRenderer>) {
        let report = self.collect(renderer, maps, |renderer| {
            for line in renderer.kept_lines() {
                let _ = writeln!(io::stderr(), "{line}");
            }
        });
        if let Some(report) = report {
            report.emit(&mut io::stderr());
        }
    }

    /// Use the existing single try_lock for both reports. The ordinary statistics
    /// run as before, including when the diagnostic is off or already claimed.
    fn collect<T>(
        &self,
        renderer: &Mutex<T>,
        traces: fn(&mut T) -> [Slot<'_>; 3],
        kept: impl FnOnce(&T),
    ) -> Option<Report> {
        let claim = || {
            self.0
                .as_ref()
                .is_some_and(|flag| !flag.swap(true, Ordering::Relaxed))
        };
        match renderer.try_lock() {
            Ok(mut held) => {
                let first = claim();
                kept(&held);
                self.0.as_ref()?;
                // A previous busy close could not take the traces. Discard them
                // now, without turning that incomplete outcome into a success.
                let owned = traces(&mut held).map(Option::take);
                first.then(|| Report::complete(owned))
            }
            Err(TryLockError::WouldBlock) => claim().then_some(Report::Incomplete("busy")),
            Err(TryLockError::Poisoned(error)) => {
                self.0.as_ref()?;
                let first = claim();
                drop(traces(&mut error.into_inner()).map(Option::take));
                first.then_some(Report::Incomplete("poisoned"))
            }
        }
    }
}

impl Report {
    fn complete(owned: [Option<Box<Trace>>; 3]) -> Self {
        match owned {
            [Some(draw), Some(fetch), Some(compute)] => {
                Self::Complete([draw, fetch, compute], Trace::finish_time())
            }
            _ => Self::Incomplete("missing-map"),
        }
    }

    fn emit(self, out: &mut impl Write) {
        match self {
            Self::Incomplete(reason) => {
                let _ = writeln!(out, "source-miss incomplete reason={reason}");
            }
            Self::Complete(traces, end) => {
                for trace in traces {
                    if trace.write_to(out, end).is_err() {
                        break;
                    }
                }
            }
        }
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        if self
            .closed
            .as_ref()
            .is_some_and(|v| v.load(Ordering::Relaxed))
        {
            return;
        }
        // A renderer without a window close still reports on destruction.
        #[cfg(not(test))]
        let _ = self.write_to(&mut io::stderr(), Self::finish_time());
        #[cfg(test)]
        tests::fallback(self);
    }
}

#[cfg(test)]
#[path = "tests/draw_replay_close.rs"]
mod draw_replay_close;
#[cfg(test)]
#[path = "tests/source_close.rs"]
mod tests;
