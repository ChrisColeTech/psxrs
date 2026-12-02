mod called;
mod channel;
mod closed;
mod context;
mod faults;
mod guest_access;
mod guest_call;
mod image;
mod progress;
mod protect;
mod trace;
mod workers;

use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use channel::{Channel, Event};
use context::Context;
use faults::Faults;
use os::{Backend, Call, ImportTrace, RegistryError, Value};

use crate::lift::Manifest;

/// How long a run that ends on a failed import waits for the calls still running.
const FAULT_LEAVE: Duration = Duration::from_secs(2);

#[cfg(test)]
#[path = "tests/lift_protocol.rs"]
mod tests;

/// Runs the package once: its calls, and how many there were. A `continuing` run keeps none.
pub(super) fn execute(
    root: &Path,
    manifest: &Manifest,
    memory: super::MemorySizes,
    devices: &super::families::Devices,
    continuing: bool,
) -> Result<(Vec<ImportTrace>, u64), String> {
    let (mut child, stdin, stdout) = image::spawn(root, continuing)?;
    let (sender, events) = mpsc::channel();
    let faults = Arc::new(Faults::new(sender.clone()));
    let channel = Channel::new(stdin, stdout, sender);
    let closed = super::late_modules::closed(manifest);
    let access = Arc::new(guest_access::Access::open(channel.clone(), &child, closed)?);
    let gpu_access: Arc<dyn os::GuestAccess> = access.clone();
    // Shared by every call's thread: a clone of the registry itself copies every function in it.
    let registry = Arc::new(
        super::registry(manifest, memory, devices, gpu_access)
            .map_err(|error| error.to_string())?,
    );
    if continuing {
        // The run goes on into the game, and its calls are compared with nothing. A failed one
        // is reported as it happens.
        registry.forget_calls().map_err(|error| error.to_string())?;
    }
    let hosts = host_imports(manifest);
    let mut workers = workers::Workers::new();
    let mut done = None;
    let mut fault = None;
    loop {
        let line = match events.recv().map_err(|error| error.to_string())? {
            Event::Request(line) => line,
            Event::PeerExit => break,
            Event::Error(error) => return Err(error),
            Event::Fault(error) => {
                fault = Some(error);
                break;
            }
        };
        if line.starts_with("DONE ") {
            if !continuing && !line.starts_with("DONE 2 1 ") {
                return Err(format!("lift did not reach deliberate boundary: {line}"));
            }
            done = Some(line);
            break;
        }
        let context = Context::parse(&line, channel.clone(), Arc::clone(&access))?;
        let (library, nid) = import_of(&hosts, context.index())?;
        let (library, nid) = (library.to_owned(), nid.to_owned());
        let worker_registry = Arc::clone(&registry);
        let worker_channel = channel.clone();
        let worker_faults = Arc::clone(&faults);
        workers.run(Box::new(move || {
            if trace::imports()
                && matches!(
                    nid.as_str(),
                    "6UgtwV+0zb4" | "9UK1vLZQft4" | "tn3VlD0hG60" | "WKAXJ4XBPQ4"
                )
            {
                trace::write(&trace::start_line(
                    &library,
                    &nid,
                    &trace::Site::of(&context),
                ));
            }
            let start = Instant::now();
            let result = worker_registry.call(Call {
                backend: Backend::Lift,
                thread: context.thread(),
                module: &library,
                nid: &nid,
                caller: context.caller(),
                args: &context,
            });
            let (took, thread) = (start.elapsed(), context.thread());
            if trace::imports() {
                let site = trace::Site::of(&context);
                trace::write(&trace::import_line(&library, &nid, &site, &result));
            }
            progress::record(&library, &nid, thread, &context, &result, took);
            if trace::threads() && lifecycle_nid(&nid) {
                trace::write(&trace::thread_line(&nid, context.thread(), &result));
            }
            if let Err(error) = &result {
                let site = trace::Site::of(&context);
                worker_faults.record(&library, &nid, &site, error);
            }
            // The response channel is advisory: after the lifecycle stop the child may
            // already be gone, and the reported fault plus its exit status carry the run
            // result, so a failed write never becomes the reported boundary.
            let _ = respond(&worker_channel, context.request(), result);
        }))?;
    }
    faults.end();
    if done.is_some() {
        // A thread that failed while main's end was being read is still the run's result. (After
        // a guest that went away, it is only what that did to the calls it had open.)
        fault = fault.or_else(|| events.try_iter().find_map(Event::fault));
    }
    if let Some(fault) = fault {
        // The guest cannot be asked to stop: main may wait for the thread that failed. A guest
        // that is already going cannot be ended and needs no more than the wait.
        let _ = child.kill();
        registry.stop_lifecycle();
        workers.leave(FAULT_LEAVE);
        child.wait().map_err(|error| error.to_string())?;
        return Err(format!("lift guest stopped at {fault}"));
    }
    registry.stop_lifecycle();
    workers.finish()?;
    let status = child.wait().map_err(|error| error.to_string())?;
    let Some(done) = done else {
        return Err(format!("lift peer exited before DONE with {status}"));
    };
    if !status.success() {
        // DONE halted boundary-hit boundary callsite unsupported class rip source kind.
        return Err(format!("lift-image exited {status}: {}", done.trim_end()));
    }
    let trace = registry.trace().map_err(|error| error.to_string())?;
    Ok((trace, registry.calls()))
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
