//! Guest memory imported ahead, off the command thread (docs/waves/FLWIN-STALL.md item 2). A
//! draw's V# may cover a whole pool (First Light binds 640 MiB at 3.7 s and 2.5 GiB at its
//! level load), and importing it when the draw comes was a stall of up to 2 s: the driver pins
//! the pages as it imports (`NtGdiDdDDICreateAllocation`, about 2.5 GB/s). When the lane path
//! first sees the live sections (`WaveMemory::follow`) each run of neighbouring sections is
//! asked for here, and one worker imports it whole; `shared` then finds any span inside a run
//! in it (`covering`), so a draw's range over many cells binds there with no import of its own,
//! and memory already imported is never imported again. Memory taken away (`forget`) lets the
//! runs go; their holders keep theirs until they let go.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::{GuestChunk, SHARED, covering, device_of, import};
use crate::services::platform::context::Context;

/// One run to import: on which device, where in this process, how many bytes, and the
/// `EPOCH` it was asked in (a run asked before memory was taken away is not imported).
struct Job {
    context: Arc<Context>,
    pointer: usize,
    bytes: u64,
    epoch: u64,
}

/// Counts the times memory was taken away.
static EPOCH: AtomicU64 = AtomicU64::new(0);
/// Imports a draw or a dispatch is making now. The driver takes one import at a time and
/// lets the thread that just made one take the next (First Light: a draw's 116 MiB import
/// waited 1.6 s behind 19 imported ahead), so the worker starts none while this is not 0,
/// and leaves a gap after each.
pub(in crate::services::platform) static FOREGROUND: AtomicUsize = AtomicUsize::new(0);
/// The step the worker waits in for an import made now.
const GAP: Duration = Duration::from_millis(2);
/// The gap after each import made ahead: its pinning stalls the game's threads, so at most
/// one step (about 13 ms) falls in most frames.
const PACE: Duration = Duration::from_millis(25);
/// The runs imported, held until memory is taken away.
static HELD: Mutex<Vec<Arc<GuestChunk>>> = Mutex::new(Vec::new());
/// The runs asked for in this epoch (device, pointer, bytes), and the worker's queue.
static ASKED: Mutex<Asked> = Mutex::new((BTreeSet::new(), None));

/// The (device, host pointer, bytes) asked for, and the worker's queue once it is made.
type Asked = (BTreeSet<(u64, usize, u64)>, Option<Sender<Job>>);

/// Asks for each run (host pointer, bytes) not asked for since memory was last taken away.
pub(in crate::services::platform) fn ask(context: &Arc<Context>, runs: &[(usize, u64)]) {
    let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    let device = device_of(context);
    let epoch = EPOCH.load(Ordering::Acquire);
    for &(pointer, bytes) in runs {
        if !asked.0.insert((device, pointer, bytes)) {
            continue;
        }
        let queue = asked.1.get_or_insert_with(worker);
        let context = Arc::clone(context);
        let job = Job {
            context,
            pointer,
            bytes,
            epoch,
        };
        // A worker that is gone imports nothing; the draws import as they always did.
        let _ = queue.send(job);
    }
}

/// Memory was taken away: the runs imported are let go of, and those asked for are not made.
pub(in crate::services::platform) fn forget() {
    EPOCH.fetch_add(1, Ordering::AcqRel);
    HELD.lock().unwrap_or_else(PoisonError::into_inner).clear();
    ASKED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .0
        .clear();
}

fn worker() -> Sender<Job> {
    let (queue, jobs) = channel::<Job>();
    let named = std::thread::Builder::new().name("gpu-import-ahead".into());
    let spawned = named.spawn(move || {
        for job in jobs {
            while FOREGROUND.load(Ordering::Acquire) > 0 {
                std::thread::sleep(GAP);
            }
            run(&job);
            std::thread::sleep(PACE);
        }
    });
    if let Err(error) = spawned {
        eprintln!("gpu: no thread imports guest memory ahead: {error}");
    }
    queue
}

fn run(job: &Job) {
    let current = || EPOCH.load(Ordering::Acquire) == job.epoch;
    let device = device_of(&job.context);
    let held = |live: &super::Shared| covering(live, device, job.pointer, job.bytes).is_some();
    if !current() || held(&SHARED.lock().unwrap_or_else(PoisonError::into_inner)) {
        return;
    }
    let context = &job.context;
    let host = ash::ext::external_memory_host::Device::new(&context.instance, &context.device);
    let piece = match import(context, &host, job.pointer, job.bytes) {
        Ok(piece) => piece,
        Err(error) => {
            eprintln!(
                "gpu: guest memory {:#x} bytes not imported ahead: {error}",
                job.bytes
            );
            return;
        }
    };
    let chunk = Arc::new(GuestChunk::of(context, piece));
    let mut live = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    if !current() {
        return;
    }
    let key = (device, job.pointer, job.bytes);
    live.insert(key, Arc::downgrade(&chunk));
    HELD.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(chunk);
}
