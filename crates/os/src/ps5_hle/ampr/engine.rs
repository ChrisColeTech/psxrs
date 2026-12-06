//! The AMPR submission engines, APR's and AMM's: seven priorities (AMM's submissions use the
//! first three), one host worker each (`worker.rs`). A submission takes the commands recorded
//! so far and is queued at its priority; the submitting call returns at once. Waiters on a
//! submission's id block until it is complete.
//! AMM and APR share 256 32-bit counters; the first 128 are the application's.
//! reference-matched: rps5e `ps5hle/ampr/engine.rs:5-140,260-290` (queues, ids, counters).

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Instant;

use super::amm_pool::Pool;
use super::buffer::Command;
use super::lanes::Lanes;
use super::reads::Reader;
use crate::{GuestAccess, GuestMapper, RegistryError};

pub(super) const PRIORITIES: usize = 7;
pub(super) const APP_COUNTERS: u8 = 128;
const NO_SUCH: u64 = 0x8002_0003;

pub(super) struct Submission {
    pub(super) commands: Vec<(u64, Command)>,
    pub(super) next: usize,
    /// Where `{result, errorOffset}` goes (0: nowhere).
    pub(super) result: u64,
    /// 0: nobody waits by id.
    pub(super) id: u32,
    /// When it was submitted (`usage.rs`).
    pub(super) queued: Instant,
}

pub(super) type Queues = Vec<VecDeque<Submission>>;
pub(super) type Counters = [AtomicU32; 256];

/// What an engine runs its commands against; the AMM engine also maps (`amm`).
pub(super) struct Parts {
    pub(super) memory: Arc<dyn GuestAccess>,
    pub(super) reader: Arc<Mutex<Reader>>,
    pub(super) counters: Arc<Counters>,
    pub(super) amm: Option<Amm>,
    /// The read lanes (APR's engine; `lanes.rs`).
    pub(super) lanes: Option<Lanes>,
}

pub(super) struct Amm {
    pub(super) mapper: Arc<dyn GuestMapper>,
    pub(super) pool: Arc<Mutex<Pool>>,
}

pub(super) struct Shared {
    name: &'static str,
    pub(super) queues: Mutex<Queues>,
    pub(super) wake: Condvar,
    /// The next id, and the ids handed out with whether they are complete.
    pub(super) ids: Mutex<(u32, HashMap<u32, bool>)>,
    pub(super) finished: Condvar,
    pub(super) counters: Arc<Counters>,
    pub(super) memory: Arc<dyn GuestAccess>,
    pub(super) reader: Arc<Mutex<Reader>>,
    pub(super) amm: Option<Amm>,
    pub(super) lanes: Option<Lanes>,
    worker: OnceLock<()>,
}

pub(super) fn counters() -> Arc<Counters> {
    Arc::new([const { AtomicU32::new(0) }; 256])
}

#[derive(Clone)]
pub(super) struct Engine(Arc<Shared>);

pub(super) fn poisoned() -> RegistryError {
    RegistryError::new("libSceAmpr", "engine", "lock poisoned")
}

impl Shared {
    pub(super) fn name(&self) -> &'static str {
        self.name
    }
}

impl Engine {
    /// An engine whose worker thread is named `name`.
    pub(super) fn new(name: &'static str, parts: Parts) -> Self {
        Self(Arc::new(Shared {
            name,
            queues: Mutex::new((0..PRIORITIES).map(|_| VecDeque::new()).collect()),
            wake: Condvar::new(),
            ids: Mutex::new((1, HashMap::new())),
            finished: Condvar::new(),
            counters: parts.counters,
            memory: parts.memory,
            reader: parts.reader,
            amm: parts.amm,
            lanes: parts.lanes,
            worker: OnceLock::new(),
        }))
    }

    /// An id to wait on with `wait`, never 0.
    pub(super) fn new_id(&self) -> Result<u32, RegistryError> {
        let mut ids = self.0.ids.lock().map_err(|_| poisoned())?;
        let id = ids.0.max(1);
        ids.0 = id.wrapping_add(1);
        ids.1.insert(id, false);
        Ok(id)
    }

    /// Queues `commands` at `priority`; `ends` is the result address and the id.
    pub(super) fn submit(
        &self,
        priority: usize,
        commands: Vec<(u64, Command)>,
        (result, id): (u64, u32),
    ) -> Result<(), RegistryError> {
        let shared = Arc::clone(&self.0);
        let mut started = Ok(());
        self.0.worker.get_or_init(|| {
            let spawned = std::thread::Builder::new()
                .name(shared.name.to_owned())
                .spawn(move || super::worker::run(&shared));
            if let Err(error) = spawned {
                started = Err(RegistryError::new(
                    "libSceAmpr",
                    "worker",
                    error.to_string(),
                ));
            }
        });
        started?;
        let submission = Submission {
            commands,
            next: 0,
            result,
            id,
            queued: Instant::now(),
        };
        super::usage::submitted();
        let mut queues = self.0.queues.lock().map_err(|_| poisoned())?;
        if let Some(queue) = queues.get_mut(priority) {
            queue.push_back(submission);
        }
        self.0.wake.notify_one();
        Ok(())
    }

    /// Blocks until submission `id` is complete and forgets it: 0, or ESRCH for an id that is
    /// not pending.
    pub(super) fn wait(&self, id: u32) -> Result<u64, RegistryError> {
        let mut ids = self.0.ids.lock().map_err(|_| poisoned())?;
        if !ids.1.contains_key(&id) {
            return Ok(NO_SUCH);
        }
        while ids.1.get(&id) == Some(&false) {
            ids = self.0.finished.wait(ids).map_err(|_| poisoned())?;
        }
        ids.1.remove(&id);
        Ok(0)
    }
}
