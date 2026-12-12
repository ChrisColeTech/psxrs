//! The host's side of protocol 2's import slots (`services/platform/slots.rs`): one worker per
//! guest thread that calls, started when its thread first rings the door. A worker spins on its
//! slot for `SPIN_MICROS` after each answer and then sleeps on the slot's event, so a thread
//! that calls often is answered without a system call or a hand-off, and an idle one costs an
//! event wait. Each thread's calls stay in order (it makes one at a time), and every call goes
//! through `serve`, as one from the pipe does. A call's callbacks into the title run on its own
//! thread (`slot_callbacks`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use os::{Registry, Value};

#[path = "slot_callbacks.rs"]
mod slot_callbacks;

use slot_callbacks::SlotCallbacks;

use super::channel::Channel;
use super::context::{Callbacks, Context};
use super::faults::Faults;
use super::guest_access::Access;
use super::imports::Bound;
use super::sampler::marks;
use super::serve::serve;
use super::transit::{self, Step};
use crate::constants::slots as words;
use crate::services::platform::{SlotRequest, Slots};

/// What every worker shares.
pub(super) struct Shared {
    pub imports: Arc<Bound>,
    pub registry: Arc<Registry>,
    pub faults: Arc<Faults>,
    pub channel: Channel,
    pub access: Arc<Access>,
    /// The title's hooks (`slot_hooks`); none answers every hook 0.
    pub hook: Option<crate::cli::lift_run::frames_ahead::Hook>,
}

/// A new block for one run of the image, by a name of its own.
pub(super) fn create() -> Result<(String, Arc<Slots>), String> {
    static RUNS: AtomicU64 = AtomicU64::new(0);
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let name = format!("Local\\psxrs-lift-{}-{run}", std::process::id());
    Ok((name.clone(), Arc::new(Slots::create(&name)?)))
}

pub(super) struct SlotWorkers {
    slots: Arc<Slots>,
    door: Option<JoinHandle<()>>,
    workers: Arc<Mutex<Vec<JoinHandle<()>>>>,
}

impl SlotWorkers {
    pub(super) fn start(slots: Arc<Slots>, shared: Shared) -> Result<Self, String> {
        let workers = Arc::new(Mutex::new(Vec::new()));
        let (door_slots, door_workers) = (Arc::clone(&slots), Arc::clone(&workers));
        let door = std::thread::Builder::new()
            .name("lift-slot-door".to_owned())
            .spawn(move || open_doors(door_slots, Arc::new(shared), door_workers))
            .map_err(|error| error.to_string())?;
        Ok(Self {
            slots,
            door: Some(door),
            workers,
        })
    }

    /// After lifecycle cancellation, joins every worker; none is detached on a timeout.
    pub(super) fn finish(mut self) {
        self.slots.stop();
        if let Some(door) = self.door.take() {
            let _ = door.join();
        }
        let workers = self
            .workers
            .lock()
            .map(|mut held| std::mem::take(&mut *held));
        let workers = workers.unwrap_or_else(|lock| std::mem::take(&mut *lock.into_inner()));
        for worker in workers {
            let _ = worker.join();
        }
    }
}

/// A run that ends early (an error) still ends every wait; its workers then end by themselves.
impl Drop for SlotWorkers {
    fn drop(&mut self) {
        self.slots.stop();
    }
}

/// Starts a worker for each slot in use that has none. Thread ids are reused, so a slot is used
/// again after its thread retired it: its worker ends on the retirement (`next_request`), is
/// joined here, and the slot's next thread gets a new one. A worker that has not seen the
/// retirement yet when the next thread starts simply serves that thread.
fn open_doors(slots: Arc<Slots>, shared: Arc<Shared>, workers: Arc<Mutex<Vec<JoinHandle<()>>>>) {
    let mut running: Vec<Option<JoinHandle<()>>> = (0..words::SLOTS).map(|_| None).collect();
    while !slots.stopped() {
        slots.wait_door(100);
        for (slot, running) in running.iter_mut().enumerate().skip(1) {
            if running.as_ref().is_some_and(JoinHandle::is_finished) {
                let _ = running.take().map(JoinHandle::join);
            }
            if running.is_some() || slots.active(slot) != words::IN_USE {
                continue;
            }
            let (worker_slots, worker_shared) = (Arc::clone(&slots), Arc::clone(&shared));
            let worker = std::thread::Builder::new()
                .name(format!("lift-slot-{slot}"))
                .spawn(move || work(&worker_slots, &worker_shared, slot));
            match worker {
                Ok(worker) => *running = Some(worker),
                Err(error) => {
                    shared
                        .faults
                        .transport(format!("lift slot {slot} worker: {error}"));
                    slots.stop();
                }
            }
        }
    }
    // `finish` joins what is still running.
    let mut held = workers.lock().unwrap_or_else(|lock| lock.into_inner());
    held.extend(running.into_iter().flatten());
}

fn work(slots: &Arc<Slots>, shared: &Arc<Shared>, slot: usize) {
    let spin = Duration::from_micros(words::SPIN_MICROS);
    let link: Arc<dyn Callbacks> = Arc::new(SlotCallbacks::new(slots, shared, slot));
    while let Some(request) = slots.next_request(slot, spin) {
        handle(slots, shared, slot, &request, &link);
    }
}

/// Serves one import call from slot `slot` and answers it; its callbacks go through `link`.
fn handle(
    slots: &Slots,
    shared: &Shared,
    slot: usize,
    request: &SlotRequest,
    link: &Arc<dyn Callbacks>,
) {
    if request.index == words::HOOK {
        super::slot_hooks::answer(slots, slot, request, shared.hook.as_ref(), link);
        return;
    }
    let received = transit::now();
    transit::picked(request.request, request.thread, received);
    let memory = (shared.channel.clone(), &shared.access);
    let context = Context::from_slot(request, memory, Arc::clone(link));
    let (kind, value) = answer(request, &context, shared, received);
    slots.answer(slot, kind, value);
    transit::step(request.request, Step::Written);
}

fn answer(
    request: &SlotRequest,
    context: &Context,
    shared: &Shared,
    at: Option<u64>,
) -> (u32, u64) {
    let index = request.index as usize;
    let import = match shared.imports.get(index) {
        Ok(import) => import,
        Err(error) => {
            shared.faults.transport(error);
            return (words::ERROR, 0);
        }
    };
    marks::enter(request.thread, index, request.caller);
    transit::queued(request.request, at, context);
    match serve(context, import, &shared.registry, &shared.faults) {
        Ok(Value::Integer(value)) => (words::INTEGER, value),
        Ok(Value::Float(value)) => (words::FLOAT, value.to_bits()),
        Err(_) => (words::ERROR, 0),
    }
}
