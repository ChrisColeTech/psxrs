//! Host threads writing the guest's area with `NtWriteVirtualMemory`, as psxrs's labels, DMA
//! and import outputs do, with the same stop handshake as the guest's writers.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::thread::JoinHandle;

use crate::kinds::Random;
use crate::race::spin;
use crate::sys::{PAGE, Process};

struct State {
    pause: AtomicU32,
    parked: AtomicU32,
    quit: AtomicU32,
    writes: AtomicU64,
}

pub struct HostWriters {
    state: Arc<State>,
    threads: Vec<JoinHandle<()>>,
}

impl HostWriters {
    pub fn start(count: usize, process: Process, base: u64, size: u64) -> HostWriters {
        let state = Arc::new(State {
            pause: AtomicU32::new(0),
            parked: AtomicU32::new(0),
            quit: AtomicU32::new(0),
            writes: AtomicU64::new(0),
        });
        let threads = (0..count)
            .map(|index| {
                let state = state.clone();
                std::thread::spawn(move || write(&state, process, base, size, index as u64))
            })
            .collect();
        HostWriters { state, threads }
    }

    pub fn stop(&self) {
        self.state.parked.store(0, Ordering::SeqCst);
        self.state.pause.fetch_add(1, Ordering::SeqCst);
        while (self.state.parked.load(Ordering::SeqCst) as usize) < self.threads.len() {
            std::hint::spin_loop();
        }
    }

    pub fn resume(&self) {
        self.state.pause.fetch_add(1, Ordering::SeqCst);
    }

    pub fn finish(self) -> u64 {
        self.state.quit.store(1, Ordering::SeqCst);
        for thread in self.threads {
            let _ = thread.join();
        }
        self.state.writes.load(Ordering::SeqCst)
    }
}

fn write(state: &State, process: Process, base: u64, size: u64, index: u64) {
    let mut random = Random(0x7777_1234 ^ (index + 3) << 32);
    let pages = size / PAGE as u64;
    let mut counter = 0u64;
    while state.quit.load(Ordering::Relaxed) == 0 {
        let pause = state.pause.load(Ordering::SeqCst);
        if pause & 1 == 1 {
            state.parked.fetch_add(1, Ordering::SeqCst);
            while state.pause.load(Ordering::SeqCst) == pause
                && state.quit.load(Ordering::Relaxed) == 0
            {
                std::hint::spin_loop();
            }
            continue;
        }
        counter += 1;
        let r = random.next();
        // Small writes, and one in four large (up to 64 KB, over many pages), because the kernel
        // copies a large one another way.
        let large = (r >> 60) & 3 == 0;
        let most = if large {
            (64 * 1024).min(size as usize)
        } else {
            512
        };
        let length = (8 + (r as usize % most)) & !7;
        let length = length.clamp(8, size as usize);
        let start = ((r >> 8) % (pages * PAGE as u64 - length as u64 + 1)) & !7;
        let bytes: Vec<u8> = (0..length)
            .map(|at| (counter as u8) ^ (at as u8) ^ 0xa5)
            .collect();
        if process.write(base + start, &bytes) {
            state.writes.fetch_add(1, Ordering::Relaxed);
        }
        spin(random.next() % 2_000);
    }
}
