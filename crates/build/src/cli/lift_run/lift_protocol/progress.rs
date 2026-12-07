//! `PSXRS_LIFT_PROGRESS`: how far a long run has got, without a line per import. It prints each
//! file open (by path), seek, read and close with its time, and about every ten seconds how many
//! imports were answered and which were called most, by guest thread. A run with no import in
//! that time prints no count until its next one, and that line says how long it covers.
//! Its counts are of the imports that reach the host. An image that answers `scePthreadSelf`
//! itself prints those on lines of its own (`lift image: ...`, `lift/runner_transport_c.rs`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use os::{Args, RegistryError, Value};

use super::called::Called;
use super::trace;

mod flags;

const INTERVAL_MS: u64 = 10_000;
const PATH_LIMIT: usize = 1024;
/// An import the host took this long to answer gets a line of its own.
const SLOW_IMPORT: Duration = Duration::from_millis(300);

static PROGRESS: LazyLock<Option<Progress>> = LazyLock::new(|| {
    std::env::var_os("PSXRS_LIFT_PROGRESS").map(|_| Progress {
        start: Instant::now(),
        answered: Answered::default(),
        called: Mutex::default(),
    })
});

struct Progress {
    start: Instant,
    answered: Answered,
    called: Mutex<Called>,
}

/// The imports answered since the last count line, and when that line was.
#[derive(Default)]
struct Answered {
    count: AtomicU64,
    last_ms: Mutex<u64>,
}

impl Answered {
    /// Counts one import. At the end of an interval, the number answered and its length.
    fn one(&self, now_ms: u64) -> Option<(u64, u64)> {
        self.count.fetch_add(1, Ordering::Relaxed);
        let mut last = self.last_ms.try_lock().ok()?;
        let length = now_ms.saturating_sub(*last);
        if length < INTERVAL_MS {
            return None;
        }
        *last = now_ms;
        Some((self.count.swap(0, Ordering::Relaxed), length))
    }
}

/// Reports one import the host `took` this long to answer, when the switch is set.
pub(super) fn record(
    (library, nid): (&str, &str),
    (thread, caller): (u64, u64),
    args: &dyn Args,
    result: &Result<Value, RegistryError>,
    took: Duration,
) {
    let Some(progress) = PROGRESS.as_ref() else {
        return;
    };
    let now = progress.start.elapsed().as_millis() as u64;
    let line = file_line(library, nid, thread, args, result);
    let line = line.or_else(|| amm_line(library, nid, (thread, caller), args));
    let at = (thread, caller);
    // One call that took this long on the host stalls the game thread that made it (p8: a
    // 3.5 s stall of GTA VI's loading screen).
    if took >= SLOW_IMPORT {
        let ms = took.as_millis();
        trace::write(&format!(
            "lift progress {now} ms: thread={thread} slow import {library} {nid} took {ms} ms \
             from {caller:#x}\n"
        ));
    }
    if let Some(line) = line.or_else(|| flags::line((library, nid), at, args, result, took)) {
        trace::write(&format!("lift progress {now} ms: {line}\n"));
    }
    let mut shown = String::new();
    let counted = progress.answered.one(now);
    if let Ok(mut called) = progress.called.lock() {
        called.add(thread, library, nid, took);
        if counted.is_some() {
            shown = called.take();
        }
    }
    if let Some((count, length)) = counted {
        trace::write(&format!(
            "lift progress {now} ms: {count} imports answered in {length} ms; {shown}\n"
        ));
    }
}

/// What a file call did; `None` for any other import.
fn file_line(
    library: &str,
    nid: &str,
    thread: u64,
    args: &dyn Args,
    result: &Result<Value, RegistryError>,
) -> Option<String> {
    if library != "libkernel" {
        return None;
    }
    let argument = |index| args.integer(index).unwrap_or_default();
    let what = match nid {
        "1G3lF1Gg1k8" => format!("open {}", path(args, argument(0))),
        "oib76F-12fk" => format!(
            "seek file={} offset={:#x} whence={}",
            argument(0),
            argument(1),
            argument(2)
        ),
        "Cg4srZ6TKbU" => format!("read file={} size={:#x}", argument(0), argument(2)),
        "UK2Tl2DWUns" => format!("close file={}", argument(0)),
        _ => return None,
    };
    let answer = match result {
        Ok(Value::Integer(value)) => format!("{value:#x}"),
        other => format!("{other:?}"),
    };
    Some(format!("thread={thread} {what} -> {answer}"))
}

/// An AMM submission (`sceAmprAmmSubmitCommandBuffer`): its thread and call site. They are few,
/// and their counter writes are what APR reads wait on (GTA VI's loads).
fn amm_line(
    library: &str,
    nid: &str,
    (thread, caller): (u64, u64),
    args: &dyn Args,
) -> Option<String> {
    if (library, nid) != ("libSceAmpr", "lwS-7y3jcBI") {
        return None;
    }
    let argument = |index| args.integer(index).unwrap_or_default();
    Some(format!(
        "thread={thread} amm submit buffer={:#x} size={:#x} priority={} from {caller:#x}",
        argument(0),
        argument(1),
        argument(2)
    ))
}

/// The guest's path, read a byte at a time so that it never reads past its end.
fn path(args: &dyn Args, address: u64) -> String {
    let mut bytes = Vec::new();
    let mut byte = [0u8];
    while bytes.len() < PATH_LIMIT {
        let at = address.wrapping_add(bytes.len() as u64);
        if args.read_memory(at, &mut byte).is_err() || byte[0] == 0 {
            break;
        }
        bytes.push(byte[0]);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
#[path = "../tests/progress.rs"]
mod tests;
