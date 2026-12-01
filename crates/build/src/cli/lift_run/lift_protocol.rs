mod channel;
mod context;
mod guest_access;
mod guest_call;

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use channel::{Channel, Event};
use context::Context;
use os::{Args, Backend, Call, ImportTrace, RegistryError, Value};

use crate::lift::Manifest;

/// Whether an import's error is the run's stop. A wait released by the lifecycle stop that
/// follows main's `DONE` is a consequence of that stop, never the stop itself, so it must not
/// hide main's own halt (session 5: inFAMOUS reported a released `scePthreadCondWait`).
fn is_fault(error: &RegistryError) -> bool {
    error.kind != os::LIFECYCLE_STOP
}

#[cfg(test)]
#[path = "tests/lift_protocol.rs"]
mod tests;

pub(super) fn execute(
    root: &Path,
    manifest: &Manifest,
    memory: super::MemorySizes,
    graphics: &Arc<super::graphics::Graphics>,
    continuing: bool,
) -> Result<Vec<ImportTrace>, String> {
    let mut child = Command::new(root.join("lift-image.exe"))
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "lift stdin missing".to_owned())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "lift stdout missing".to_owned())?;
    let (channel, events) = Channel::new(stdin, stdout);
    let access = Arc::new(guest_access::Access::open(channel.clone(), &child));
    let registry = super::registry(manifest, memory, graphics.clone(), access)
        .map_err(|error| error.to_string())?;
    let hosts = host_imports(manifest);
    let fault = Arc::new(Mutex::new(None::<String>));
    let mut workers = Vec::new();
    let mut done = None;
    loop {
        let line = match events.recv().map_err(|error| error.to_string())? {
            Event::Request(line) => line,
            Event::PeerExit => break,
            Event::Error(error) => return Err(error),
        };
        if line.starts_with("DONE ") {
            if !continuing && !line.starts_with("DONE 2 1 ") {
                return Err(format!("lift did not reach deliberate boundary: {line}"));
            }
            done = Some(line);
            break;
        }
        let context = Context::parse(&line, channel.clone())?;
        let (library, nid) = import_of(&hosts, context.index())?;
        let (library, nid) = (library.to_owned(), nid.to_owned());
        let worker_registry = registry.clone();
        let worker_channel = channel.clone();
        let worker_fault = Arc::clone(&fault);
        workers.push(std::thread::spawn(move || {
            if std::env::var_os("PSXRS_X5_IMPORT_TRACE").is_some()
                && matches!(
                    nid.as_str(),
                    "6UgtwV+0zb4" | "9UK1vLZQft4" | "tn3VlD0hG60" | "WKAXJ4XBPQ4"
                )
            {
                eprintln!(
                    "lift import start: {library}:{nid} caller={:#x} thread={}",
                    context.caller(),
                    context.thread()
                );
            }
            let result = worker_registry.call(Call {
                backend: Backend::Lift,
                thread: context.thread(),
                module: &library,
                nid: &nid,
                caller: context.caller(),
                args: &context,
            });
            if std::env::var_os("PSXRS_X5_IMPORT_TRACE").is_some() {
                let argument = |index| context.integer(index).unwrap_or_default();
                let word = |index| context.stack(index).unwrap_or_default();
                eprintln!(
                    "lift import: {library}:{nid} caller={:#x} thread={} args={:#x},{:#x},{:#x} \
                     stack={:#x},{:#x} result={result:?}",
                    context.caller(),
                    context.thread(),
                    argument(0),
                    argument(1),
                    argument(2),
                    word(0),
                    word(1)
                );
            }
            if std::env::var_os("PSXRS_THREAD_TRACE").is_some() && lifecycle_nid(&nid) {
                eprintln!(
                    "thread-lifecycle backend=lift thread={} nid={} result={result:?}",
                    context.thread(),
                    nid
                );
            }
            if let Err(error) = &result
                && is_fault(error)
                && let Ok(mut fault) = worker_fault.lock()
                && fault.is_none()
            {
                *fault = Some(error.to_string());
            }
            // The response channel is advisory: after the lifecycle stop the child may
            // already be gone, and the recorded fault plus its exit status carry the run
            // result, so a failed write never becomes the reported boundary.
            let _ = respond(&worker_channel, context.request(), result);
        }));
    }
    registry.stop_lifecycle();
    for worker in workers {
        worker
            .join()
            .map_err(|_| "lift import dispatcher panicked".to_owned())?;
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    let Some(done) = done else {
        return Err(format!("lift peer exited before DONE with {status}"));
    };
    if !status.success() {
        if let Ok(fault) = fault.lock()
            && let Some(fault) = &*fault
        {
            return Err(format!("lift guest stopped at {fault}"));
        }
        // DONE halted boundary-hit boundary callsite unsupported class rip source kind.
        return Err(format!("lift-image exited {status}: {}", done.trim_end()));
    }
    registry.trace().map_err(|error| error.to_string())
}

/// The runner's index for the runtime's own thread-finish call (`LX_KEY_NEXT`), which is no
/// title's import.
const KEY_NEXT_INDEX: usize = u32::MAX as usize;

/// The (library, NID) a request's import index names.
fn import_of<'a>(hosts: &[(&'a str, &'a str)], index: usize) -> Result<(&'a str, &'a str), String> {
    if index == KEY_NEXT_INDEX {
        return Ok((os::RUNTIME_LIBRARY, os::THREAD_SPECIFIC_NEXT));
    }
    hosts
        .get(index)
        .copied()
        .ok_or_else(|| format!("import context index {index} is invalid"))
}

fn host_imports(manifest: &Manifest) -> Vec<(&str, &str)> {
    let mut values: Vec<_> = manifest
        .imports
        .iter()
        .filter(|import| import.resolution != relinker::ImportResolution::BundledGuest)
        .filter(|import| import.symbol_kind == 2)
        .map(|import| (import.library.as_str(), import.nid.as_str()))
        .collect();
    values.sort_unstable();
    values.dedup();
    values
}

fn respond(
    channel: &Channel,
    request: u64,
    result: Result<Value, RegistryError>,
) -> Result<(), String> {
    let line = match result {
        Ok(Value::Integer(value)) => format!("RETURN I {value:x}"),
        Ok(Value::Float(value)) => format!("RETURN F {:x}", value.to_bits()),
        Err(_) => "ERROR".to_owned(),
    };
    channel.respond(request, &line)
}

fn lifecycle_nid(nid: &str) -> bool {
    matches!(
        nid,
        "6UgtwV+0zb4" | "62KCwEMmzcM" | "aI+OeCz8xrQ" | "3PtV6p3QNX4" | "WKAXJ4XBPQ4"
    )
}
