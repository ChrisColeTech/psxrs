//! The APR engine's read lanes: host threads that read files into host buffers, many at once,
//! so a disk with a queue (or the OS's cache) serves a submission's reads together instead of
//! one after another. On the console the APR reads a submission's files in parallel; here a
//! USB hard disk took 5-12 ms a random read, and GTA VI's story load is about 1,500 of them per
//! 10 s. Each lane has its own open files (a handle reads one request at a time), so reads of
//! one file overlap too. Lanes only fetch bytes: guest memory is written by the engine's worker
//! in command order (`fetch.rs`), so what the title sees is the same as one read at a time.
//! The threads start at the first fetch.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::super::apr::Ids;
use super::read_ahead::{self, Blocks};
use crate::FileSource;

/// Reads in flight at once.
pub(super) const LANES: usize = 16;
/// Open files a lane keeps (as `reads.rs` does), then it closes them all.
const MOST_OPEN: usize = 512;

/// One read: file `id`, `size` bytes from `offset`.
pub(super) type Read = (u32, u64, u64);

/// A read's bytes (`None`: no such file), zeros past the file's end or after a failed read as
/// `reads.rs` gives them, and its time in the host file.
pub(super) struct Fetched {
    pub(super) bytes: Option<Vec<u8>>,
    pub(super) in_file: Duration,
}

type Job = (usize, Read, Sender<(usize, Fetched)>);

pub(in crate::ps5_hle) struct Lanes {
    ids: Ids,
    jobs: OnceLock<Mutex<Sender<Job>>>,
    /// The blocks every lane reads through (`read_ahead.rs`).
    blocks: Arc<Mutex<Blocks>>,
}

impl Lanes {
    pub(in crate::ps5_hle) fn new(ids: Ids) -> Self {
        Self {
            ids,
            jobs: OnceLock::new(),
            blocks: Arc::default(),
        }
    }

    /// Every read's result, in the order given; None when the lanes could not start (the
    /// caller reads one at a time instead).
    pub(super) fn fetch(&self, reads: &[Read]) -> Option<Vec<Fetched>> {
        let jobs = self.jobs.get_or_init(|| Mutex::new(self.start()));
        let (reply, results) = mpsc::channel();
        {
            let jobs = jobs.lock().ok()?;
            for (index, read) in reads.iter().enumerate() {
                jobs.send((index, *read, reply.clone())).ok()?;
            }
        }
        drop(reply);
        let mut found: Vec<Option<Fetched>> = (0..reads.len()).map(|_| None).collect();
        for (index, fetched) in results.iter().take(reads.len()) {
            found[index] = Some(fetched);
        }
        found.into_iter().collect()
    }

    fn start(&self) -> Sender<Job> {
        let (jobs, queue) = mpsc::channel::<Job>();
        let queue = Arc::new(Mutex::new(queue));
        for lane in 0..LANES {
            let (queue, ids) = (Arc::clone(&queue), self.ids.clone());
            let blocks = Arc::clone(&self.blocks);
            let spawned = std::thread::Builder::new()
                .name(format!("ampr-read-{lane}"))
                .spawn(move || serve(&queue, (&ids, &blocks)));
            // A lane that didn't start leaves the others; with none, fetch's replies are lost
            // with their jobs and it says None.
            drop(spawned);
        }
        jobs
    }
}

fn serve(queue: &Mutex<Receiver<Job>>, (ids, blocks): (&Ids, &Mutex<Blocks>)) {
    let mut open: HashMap<u32, Box<dyn FileSource>> = HashMap::new();
    loop {
        let job = match queue.lock() {
            Ok(queue) => queue.recv(),
            Err(_) => return,
        };
        let Ok((index, read, reply)) = job else {
            return;
        };
        let _ = reply.send((index, fetch_one(&mut open, (ids, blocks), read)));
    }
}

fn fetch_one(
    open: &mut HashMap<u32, Box<dyn FileSource>>,
    (ids, blocks): (&Ids, &Mutex<Blocks>),
    read: Read,
) -> Fetched {
    let (id, offset, size) = read;
    let missing = Fetched {
        bytes: None,
        in_file: Duration::ZERO,
    };
    if !open.contains_key(&id) {
        if open.len() >= MOST_OPEN {
            open.clear();
        }
        match ids.open(id) {
            Ok(Some(file)) => open.insert(id, file),
            _ => return missing,
        };
    }
    let Some(file) = open.get_mut(&id) else {
        return missing;
    };
    let mut bytes = vec![0u8; size as usize];
    let reading = Instant::now();
    let got = read_ahead::read(blocks, (id, file.as_mut()), offset, &mut bytes);
    let in_file = reading.elapsed();
    let got = got.min(bytes.len());
    bytes[got..].fill(0);
    Fetched {
        bytes: Some(bytes),
        in_file,
    }
}
