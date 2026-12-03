mod called;
mod channel;
mod closed;
mod context;
mod faults;
mod guest_access;
mod guest_call;
mod image;
mod imports;
mod progress;
mod protect;
pub(crate) mod sampler;
mod serve;
#[cfg(windows)]
mod slot_workers;
mod trace;
pub(crate) mod transit;
mod workers;

use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use channel::{Channel, Event};
use context::Context;
use faults::Faults;
use imports::{host_imports, import_of};
use os::{ImportTrace, RegistryError, Value};
use sampler::marks;
use transit::Step;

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
    #[cfg(windows)]
    let (slots_name, slots) = slot_workers::create()?;
    #[cfg(not(windows))]
    let slots_name = String::new();
    let (mut child, stdin, stdout) = image::spawn(root, continuing, &slots_name)?;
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
    let sampler = sampler::start(&child, root, imports::names(&hosts))?;
    #[cfg(windows)]
    let slot_workers = slot_workers::SlotWorkers::start(
        slots,
        slot_workers::Shared {
            hosts: hosts
                .iter()
                .map(|&(l, n)| (l.to_owned(), n.to_owned()))
                .collect(),
            registry: Arc::clone(&registry),
            faults: Arc::clone(&faults),
            channel: channel.clone(),
            access: Arc::clone(&access),
        },
    )?;
    let mut workers = workers::Workers::new();
    let mut done = None;
    let mut fault = None;
    let routed = (|| -> Result<(), String> {
        loop {
            let event = events.recv().map_err(|error| error.to_string())?;
            let received = transit::now();
            let line = match event {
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
            marks::enter(context.thread(), context.index(), context.caller());
            transit::queued(context.request(), received, &context);
            let worker_registry = Arc::clone(&registry);
            let worker_channel = channel.clone();
            let worker_faults = Arc::clone(&faults);
            workers.run(Box::new(move || {
                let result =
                    serve::serve(&context, &library, &nid, &worker_registry, &worker_faults);
                // The response channel is advisory: after the lifecycle stop the child may
                // already be gone, and the reported fault plus its exit status carry the run
                // result, so a failed write never becomes the reported boundary.
                let _ = respond(&worker_channel, context.request(), result);
                transit::step(context.request(), Step::Written);
            }))?;
        }
        Ok(())
    })();
    faults.end();
    if let Some(sampler) = sampler {
        sampler.finish();
    }
    if done.is_some() {
        // A thread that failed while main's end was being read is still the run's result. (After
        // a guest that went away, it is only what that did to the calls it had open.)
        fault = fault.or_else(|| events.try_iter().find_map(Event::fault));
    }
    if fault.is_some() || routed.is_err() {
        // The guest cannot be asked to stop: main may wait for the thread that failed. A guest
        // that is already going cannot be ended and needs no more than the wait.
        let _ = child.kill();
        registry.stop_lifecycle();
        #[cfg(windows)]
        slot_workers.finish();
        workers.leave(FAULT_LEAVE);
        child.wait().map_err(|error| error.to_string())?;
        routed?;
        return Err(format!(
            "lift guest stopped at {}",
            fault.unwrap_or_default()
        ));
    }
    registry.stop_lifecycle();
    #[cfg(windows)]
    slot_workers.finish();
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
