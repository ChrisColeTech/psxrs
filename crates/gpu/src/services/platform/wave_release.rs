//! PSXRS_DIAG_RETIRES only. One ReleaseMem being executed and one being followed
//! on this command thread. Never ask the device to import, record, land or wait.

use super::wave_retire_causes::{packet_name, wanted};
use super::wave_stream::Writes;
use std::cell::RefCell;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[path = "wave_release_next.rs"]
mod next;
#[path = "wave_release_report.rs"]
mod report;
pub(super) use next::full;
pub(crate) use next::{observed, wait};
pub(crate) use report::coverage;

pub(crate) fn enabled() -> bool {
    wanted()
}

type Name = &'static str;

#[derive(Default, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct Class {
    controls: String,
    rights: Name,
    waited: bool,
    following: Name,
    select: u32,
    interrupt: u32,
    bytes: u64,
    residue: u64,
    import: Name,
    deferred: Name,
    origin: Name,
    follows: bool,
    queued: bool,
    cause: Name,
    detail: Name,
}

#[derive(Default)]
struct Release {
    address: u64,
    class: Class,
    ms: u128,
    calls: u64,
    waits: u64,
    waited: Duration,
    shadow: Option<Writes>,
    end: Option<Instant>,
    next: next::Next,
}

impl Release {
    fn new(control: u32, address: u64, bytes: u64, deferred: Name) -> Self {
        let class = Class {
            select: control >> 29,
            interrupt: control >> 24 & 7,
            bytes,
            residue: address % 8,
            import: "none",
            deferred,
            origin: "-",
            cause: "-",
            detail: "-",
            ..Class::default()
        };
        Self {
            address,
            class,
            ..Self::default()
        }
    }
}

#[derive(Default)]
struct Trace {
    current: Option<Release>,
    previous: Option<Release>,
    buckets: report::Buckets,
}

impl Trace {
    fn close(&mut self) {
        if let Some(previous) = self.previous.take() {
            self.buckets.add(previous);
        }
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        self.close();
    }
}

thread_local! {
    static TRACE: RefCell<Trace> = RefCell::new(Trace::default());
}

pub(crate) fn begin(control: u32, address: u64, bytes: u64, deferred: Name) {
    TRACE.with_borrow_mut(|trace| {
        trace.current = Some(Release::new(control, address, bytes, deferred));
    });
}

pub(super) fn packet(opcode: Option<u8>) {
    TRACE.with_borrow_mut(|trace| {
        if let Some(code) = opcode {
            if let Some(last) = &mut trace.previous {
                last.next.packet(code);
            }
        } else if let Some(mut release) = trace.current.take() {
            // Include the next release's own host store in the preceding observation.
            trace.close();
            if release.ms == 0 {
                release.ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
            }
            trace.previous = Some(release);
        } else if let Some(last) = &mut trace.previous {
            last.next.packet = "-";
        }
    });
}

pub(super) fn locate(lookup: impl FnOnce(u64, u64) -> Option<u64>) {
    TRACE.with_borrow_mut(|trace| {
        let Some(r) = &mut trace.current else { return };
        let bytes = r.class.bytes;
        if bytes == 0 || r.address.checked_add(bytes).is_none() {
            return;
        }
        r.class.import = match lookup(r.address, bytes) {
            None => "missing",
            Some(offset) if offset % 4 != 0 => "unaligned",
            Some(_) => "mapped",
        };
    });
}

pub(super) fn hazard(address: u64, length: u64, follows: bool, writes: &Writes) {
    TRACE.with_borrow_mut(|trace| {
        if let Some(r) = &mut trace.current
            && (address, length) == (r.address, r.class.bytes)
        {
            r.class.origin = writes.read_origin();
            r.class.follows = follows;
            r.class.queued = writes
                .queued_ranges()
                .any(|(at, bytes)| r.overlaps(at, bytes));
        }
    });
}

pub(super) fn cleared(writes: Writes) {
    TRACE.with_borrow_mut(|trace| {
        if let Some(r) = &mut trace.current {
            // Only address metadata, no live device resources or completion proofs.
            r.shadow = Some(writes);
        }
    });
}

pub(super) fn measured(
    ms: u128,
    (_, cause, detail): (Name, Name, Name),
    waits: u64,
    time: Duration,
) {
    TRACE.with_borrow_mut(|trace| {
        if let Some(r) = &mut trace.current {
            r.ms = ms;
            r.calls += 1;
            r.waits += waits;
            r.class.waited |= waits != 0;
            r.waited += time;
            r.class.cause = if r.calls == 1 { cause } else { "multiple" };
            r.class.detail = if r.calls == 1 { detail } else { "multiple" };
            r.end = Some(Instant::now());
        }
    });
}

#[cfg(test)]
#[path = "tests/wave_release.rs"]
mod tests;
