//! The Windows two-process run: `lift-image.exe` as a child process speaking the pipe protocol,
//! its imports served by workers and slot workers, and its end (DONE, a failed import, or the
//! peer going away).

use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use os::{ImportTrace, RegistryError, Value};

use super::channel::{Channel, Event};
use super::context::Context;
use super::faults::Faults;
use super::imports::{self, Bound, host_imports};
use super::sampler::{self, marks};
use super::transit::{self, Step};
use super::{guest_access, image, serve, slot_workers, workers};
use crate::cli::lift_run as run;
use crate::lift::Manifest;

/// How long a run that ends on a failed import waits for the calls still running.
const FAULT_LEAVE: Duration = Duration::from_secs(2);

/// Runs the package once: its calls, and how many there were. A `continuing` run keeps none.
pub(in crate::cli::lift_run) fn execute(
    root: &Path,
    manifest: &Manifest,
    memory: run::MemorySizes,
    devices: &run::families::Devices,
    continuing: bool,
) -> Result<(Vec<ImportTrace>, u64), String> {
    let (slots_name, slots) = slot_workers::create()?;
    let track = guest_access::track::tracking()?;
    let names = (
        slots_name.as_str(),
        guest_access::track::name(track.as_ref()),
    );
    let (mut child, stdin, stdout) = image::spawn(root, continuing, (names.0, &names.1))?;
    let (sender, events) = mpsc::channel();
    let faults = Arc::new(Faults::new(sender.clone()));
    let channel = Channel::new(stdin, stdout, sender);
    let closed = run::late_modules::closed(manifest);
    let access = Arc::new(guest_access::Access::open(
        channel.clone(),
        &child,
        closed,
        track,
    )?);
    super::guest_device::tell(&access);
    let graphics = Arc::clone(&devices.graphics);
    let _ = access.settle.set(Box::new(move || graphics.settled()));
    let gpu_access: run::GuestMemory = (access.clone(), access.clone());
    // Shared by every call's thread: a clone of the registry itself copies every function in it.
    let registry = Arc::new(
        run::registry(manifest, memory, devices, gpu_access).map_err(|error| error.to_string())?,
    );
    devices.graphics.stop_image_on_close(&registry, &slots);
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
    let hook = super::slot_hooks::install(manifest, &access, devices, Arc::clone(&slots));
    let slot_workers = slot_workers::SlotWorkers::start(
        slots,
        slot_workers::Shared {
            imports: Arc::clone(&bound),
            registry: Arc::clone(&registry),
            faults: Arc::clone(&faults),
            channel: channel.clone(),
            access: Arc::clone(&access),
            hook,
        },
    )?;
    let mut workers = workers::Workers::new();
    let mut done = None;
    // Whether the host had begun its stop when main's DONE came (`stop_end.rs`).
    let mut stopped = false;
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
                stopped = registry.lifecycle_stopped();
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
    slot_workers.finish();
    workers.finish()?;
    let status = child.wait().map_err(|error| error.to_string())?;
    let Some(done) = done else {
        return Err(format!("lift peer exited before DONE with {status}"));
    };
    if !status.success() && !super::stop_end::host_stopped(&done, stopped, status.code()) {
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
