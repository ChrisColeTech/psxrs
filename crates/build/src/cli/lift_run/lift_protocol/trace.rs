//! The run's trace lines on stderr. Each line is formatted whole and written with one call:
//! `eprintln!` writes a line piece by piece, and the runner writes its host-exception report to
//! the same log from another process, so the pieces of the two landed inside each other.

use std::io::Write;
use std::sync::LazyLock;

use os::{Args, RegistryError, Value};

use super::context::Context;

// Every import asks these questions, so each variable is read once, at the first: reading the
// environment each time took several microseconds a call.
static IMPORTS: LazyLock<bool> = LazyLock::new(|| is_set("PSXRS_X5_IMPORT_TRACE"));
static THREADS: LazyLock<bool> = LazyLock::new(|| is_set("PSXRS_THREAD_TRACE"));

fn is_set(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

/// Whether `PSXRS_X5_IMPORT_TRACE` asks for a line per import.
pub(super) fn imports() -> bool {
    *IMPORTS
}

/// Whether `PSXRS_THREAD_TRACE` asks for a line per thread-lifecycle import.
pub(super) fn threads() -> bool {
    *THREADS
}

/// What a trace line says of an import's call site: the caller, the thread, the six integer
/// arguments and the first two stack words.
pub(super) struct Site {
    pub(super) caller: u64,
    pub(super) thread: u64,
    pub(super) integers: [u64; 6],
    pub(super) stack: [u64; 2],
}

impl Site {
    pub(super) fn of(context: &Context) -> Self {
        Self {
            caller: context.caller(),
            thread: context.thread(),
            integers: std::array::from_fn(|index| context.integer(index).unwrap_or_default()),
            stack: std::array::from_fn(|index| context.stack(index).unwrap_or_default()),
        }
    }
}

/// The line that says a blocking import has begun.
pub(super) fn start_line(library: &str, nid: &str, site: &Site) -> String {
    format!(
        "lift import start: {library}:{nid} caller={:#x} thread={}\n",
        site.caller, site.thread
    )
}

/// The line of an answered import: its caller, its arguments and its result.
pub(super) fn import_line(
    library: &str,
    nid: &str,
    site: &Site,
    result: &Result<Value, RegistryError>,
) -> String {
    let [a, b, c, d, e, f] = site.integers;
    format!(
        "lift import: {library}:{nid} caller={:#x} thread={} \
         args={a:#x},{b:#x},{c:#x},{d:#x},{e:#x},{f:#x} stack={:#x},{:#x} result={result:?}\n",
        site.caller, site.thread, site.stack[0], site.stack[1]
    )
}

/// The line of a failed import, printed whether imports are traced or not.
pub(super) fn fault_line(library: &str, nid: &str, site: &Site, error: &RegistryError) -> String {
    let name = os::nid_name(library, nid).unwrap_or(nid);
    format!(
        "lift import failed: library={library} function={name} nid={nid} thread={} \
         caller={:#x} reason={error}\n",
        site.thread, site.caller
    )
}

/// The line of a thread-lifecycle import.
pub(super) fn thread_line(nid: &str, thread: u64, result: &Result<Value, RegistryError>) -> String {
    format!("thread-lifecycle backend=lift thread={thread} nid={nid} result={result:?}\n")
}

/// Writes one finished line with one call. A failed write of a trace line is not the run's
/// result, so it is dropped.
pub(super) fn write(line: &str) {
    let _ = write_to(&mut std::io::stderr().lock(), line);
}

/// One `write` call per line; a short write is finished by `write_all`.
pub(super) fn write_to(sink: &mut impl Write, line: &str) -> std::io::Result<()> {
    sink.write_all(line.as_bytes())
}

#[cfg(test)]
#[path = "../tests/trace.rs"]
mod tests;
