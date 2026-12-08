#[cfg(windows)]
mod called;
#[cfg(windows)]
mod channel;
pub(crate) mod closed;
#[cfg(windows)]
mod context;
pub(crate) mod faults;
#[cfg(windows)]
mod guest_access;
#[cfg(windows)]
mod guest_call;
#[cfg(windows)]
mod image;
pub(crate) mod imports;
#[cfg(windows)]
mod progress;
#[cfg(windows)]
mod protect;
#[cfg(windows)]
mod sampler;
#[cfg(windows)]
mod serve;
#[cfg(windows)]
mod slot_workers;
pub(crate) mod trace;
#[cfg(windows)]
mod transit;
#[cfg(windows)]
mod workers;

#[cfg(windows)]
use std::path::Path;
#[cfg(windows)]
use std::sync::Arc;
#[cfg(windows)]
use std::sync::mpsc;
#[cfg(windows)]
use std::time::Duration;

#[cfg(windows)]
use channel::{Channel, Event};
#[cfg(windows)]
use context::Context;
#[cfg(windows)]
use faults::Faults;
#[cfg(windows)]
use imports::{Bound, host_imports};
#[cfg(windows)]
use os::{ImportTrace, RegistryError, Value};
#[cfg(windows)]
use sampler::marks;
#[cfg(windows)]
use transit::Step;

#[cfg(windows)]
use crate::lift::Manifest;

/// How long a run that ends on a failed import waits for the calls still running.
#[cfg(windows)]
const FAULT_LEAVE: Duration = Duration::from_secs(2);

#[cfg(all(test, windows))]
#[path = "tests/lift_protocol.rs"]
mod tests;

/// Runs the package once: its calls, and how many there were. A `continuing` run keeps none.
#[cfg(windows)]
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
    let track = guest_access::track::tracking()?;
    let names = (
        slots_name.as_str(),
        guest_access::track::name(track.as_ref()),
    );
    let (mut child, stdin, stdout) = image::spawn(root, continuing, (names.0, &names.1))?;
    let (sender, events) = mpsc::channel();
    let faults = Arc::new(Faults::new(sender.clone()));
    let channel = Channel::new(stdin, stdout, sender);
    let closed = super::late_modules::closed(manifest);
    let access = Arc::new(guest_access::Access::open(
        channel.clone(),
        &child,
        closed,
        track,
    )?);
    let graphics = Arc::clone(&devices.graphics);
    let _ = access.settle.set(Box::new(move || graphics.settled()));
    let gpu_access: super::GuestMemory = (access.clone(), access.clone());
    // Shared by every call's thread: a clone of the registry itself copies every function in it.
    let registry = Arc::new(
        super::registry(manifest, memory, devices, gpu_access)
            .map_err(|error| error.to_string())?,
    );
    devices.graphics.stop_registry_on_close(&registry);
    devices.graphics.report_failures(faults.gpu());
    if continuing {
        // The run goes on into the game, and its calls are compared with nothing. A failed one
        // is reported as it happens.
        registry.forget_calls().map_err(|error| error.to_string())?;
    }
    let hosts = host_imports(manifest);
    // Bound once, after the registry is complete (docs/09 P08a).
    let bound = Arc::new(Bound::new(&registry, &hosts));
    let sampler = sampler::start(&child, root, imports::names(&hosts))?;
    #[cfg(windows)]
    let slot_workers = slot_workers::SlotWorkers::start(
        slots,
        slot_workers::Shared {
            imports: Arc::clone(&bound),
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
            let index = context.index();
            bound.get(index)?;
            marks::enter(context.thread(), index, context.caller());
            transit::queued(context.request(), received, &context);
            let worker_registry = Arc::clone(&registry);
            let worker_imports = Arc::clone(&bound);
            let worker_channel = channel.clone();
            let worker_faults = Arc::clone(&faults);
            workers.run(Box::new(move || {
                // Checked above, and the table does not change during the run.
                let result = match worker_imports.get(index) {
                    Ok(import) => serve::serve(&context, import, &worker_registry, &worker_faults),
                    Err(error) => {
                        worker_faults.transport(error.clone());
                        Err(RegistryError::new("lift import", "index", error))
                    }
                };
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

#[cfg(windows)]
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
