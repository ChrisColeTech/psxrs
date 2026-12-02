//! The host's side of protocol 2's import slots (`services/platform/slots.rs`): one worker per
//! guest thread that calls, started when its thread first rings the door. A worker spins on its
//! slot for `SPIN_MICROS` after each answer and then sleeps on the slot's event, so a thread
//! that calls often is answered without a system call or a hand-off, and an idle one costs an
//! event wait. Each thread's calls stay in order (it makes one at a time), and every call goes
//! through `serve`, as one from the pipe does.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use os::{Registry, Value};

use super::channel::Channel;
use super::context::Context;
use super::faults::Faults;
use super::guest_access::Access;
use super::sampler::marks;
use super::serve::serve;
use super::transit::{self, Step};
use crate::constants::slots as words;
use crate::services::platform::{SlotRequest, Slots};

/// What every worker shares.
pub(super) struct Shared {
    pub hosts: Vec<(String, String)>,
    pub registry: Arc<Registry>,
    pub faults: Arc<Faults>,
    pub channel: Channel,
    pub access: Arc<Access>,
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

    /// Stops every wait and the door, and waits for the workers: all of them, or for `limit`.
    pub(super) fn finish(mut self, limit: Option<Duration>) {
        self.slots.stop();
        if let Some(door) = self.door.take() {
            let _ = door.join();
        }
        let workers = self.workers.lock().map(|mut held| std::mem::take(&mut *held));
        let workers = workers.unwrap_or_default();
        let end = limit.map(|limit| Instant::now() + limit);
        for worker in workers {
            match end {
                None => drop(worker.join()),
                Some(end) => {
                    while !worker.is_finished() && Instant::now() < end {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
            }
        }
    }
}

/// A run that ends early (an error) still ends every wait; its workers then end by themselves.
impl Drop for SlotWorkers {
    fn drop(&mut self) {
        self.slots.stop();
    }
}

fn open_doors(slots: Arc<Slots>, shared: Arc<Shared>, workers: Arc<Mutex<Vec<JoinHandle<()>>>>) {
    let mut started = [false; words::SLOTS];
    while !slots.stopped() {
        slots.wait_door(100);
        for slot in 1..words::SLOTS {
            if started[slot] || slots.active(slot) != words::IN_USE {
                continue;
            }
            started[slot] = true;
            let (slots, shared) = (Arc::clone(&slots), Arc::clone(&shared));
            let worker = std::thread::Builder::new()
                .name(format!("lift-slot-{slot}"))
                .spawn(move || work(&slots, &shared, slot));
            if let (Ok(worker), Ok(mut held)) = (worker, workers.lock()) {
                held.push(worker);
            }
        }
    }
}

fn work(slots: &Slots, shared: &Shared, slot: usize) {
    let spin = Duration::from_micros(words::SPIN_MICROS);
    while let Some(request) = slots.next_request(slot, spin) {
        let received = transit::now();
        transit::picked(request.request, request.thread, received);
        let context = Context::from_slot(&request, shared.channel.clone(), &shared.access);
        let (kind, value) = answer(&request, &context, shared, received);
        slots.answer(slot, kind, value);
        transit::step(request.request, Step::Written);
    }
}

fn answer(request: &SlotRequest, context: &Context, shared: &Shared, at: Option<u64>) -> (u32, u64) {
    let index = request.index as usize;
    let Ok((library, nid)) = super::import_of(&shared.hosts, index) else {
        return (words::ERROR, 0);
    };
    marks::enter(request.thread, index, request.caller);
    transit::queued(request.request, at, context);
    match serve(context, library, nid, &shared.registry, &shared.faults) {
        Ok(Value::Integer(value)) => (words::INTEGER, value),
        Ok(Value::Float(value)) => (words::FLOAT, value.to_bits()),
        Err(_) => (words::ERROR, 0),
    }
}
