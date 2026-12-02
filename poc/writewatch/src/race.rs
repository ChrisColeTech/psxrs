//! The race: F1 (reset, then read) and F2 (no lost flags), with the guest's writers storing all
//! the time. Each round resets the area and reads it (the snapshot), keeps resetting it (also
//! from other host threads), stops the writers, resets once more and reads again. A page whose
//! count never moved but whose bytes are not the snapshot's is a miss.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::host::{Guest, Settings};
use crate::host_writers::HostWriters;
use crate::kinds::Random;
use crate::sys::{PAGE, Process};

/// How a round is run: exactly as the design says, or broken on purpose (each must miss).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    Exact,
    ReadFirst,
    DropReport,
    Unlocked,
}

pub struct Race {
    pub settings: Settings,
    pub seconds: f64,
    pub resetters: usize,
    pub host_writers: usize,
    pub trim_every: u64,
    pub variant: Variant,
}

#[derive(Default, Debug)]
pub struct Outcome {
    pub rounds: u64,
    pub stores: u64,
    pub host_writes: u64,
    pub reports: u64,
    pub changed: u64,
    pub flagged: u64,
    pub misses: u64,
    pub trims: u64,
    pub errors: u64,
    /// Pages written between a read just before the reset and the snapshot just after it.
    pub window: u64,
}

/// The count of reports per page, shared by every host thread. A report and its counting are
/// one step under `lock`, as the design's tracker does; `Unlocked` leaves the lock out, so a
/// thread can be stopped between its reset and its count while another thread checks.
struct Counts {
    pages: Vec<AtomicU32>,
    lock: std::sync::Mutex<()>,
    locked: bool,
}

impl Counts {
    fn report(&self, process: Process, base: u64, size: u64, out: &mut Vec<u64>) -> bool {
        let _held = self.locked.then(|| self.lock.lock());
        if process.watch(base, size as usize, true, out).is_err() {
            return false;
        }
        for &address in out.iter() {
            self.pages[((address - base) / PAGE as u64) as usize].fetch_add(1, Ordering::SeqCst);
        }
        true
    }
}

pub fn run(race: &Race) -> Result<Outcome, String> {
    let guest = Guest::start(&race.settings)?;
    let (base, size, process) = (guest.base, guest.size, guest.process);
    let pages = (size / PAGE as u64) as usize;
    let counts = Arc::new(Counts {
        pages: (0..pages).map(|_| AtomicU32::new(0)).collect(),
        lock: std::sync::Mutex::new(()),
        locked: race.variant != Variant::Unlocked,
    });
    // `Unlocked` stops the resetters (after their counting) before each round's last check, so
    // that a miss there is a flag the kernel lost, not a count still on its way.
    let stop = Arc::new([AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)]);
    let resets = Arc::new(AtomicU64::new(0));
    let resetters: Vec<_> = (0..race.resetters)
        .map(|index| {
            let (counts, stop, resets) = (counts.clone(), stop.clone(), resets.clone());
            std::thread::spawn(move || {
                let mut random = Random(0xabcdef ^ (index as u64 + 7) << 20);
                let mut out = Vec::new();
                while stop[0].load(Ordering::Relaxed) == 0 {
                    let pause = stop[1].load(Ordering::SeqCst);
                    if pause & 1 == 1 {
                        stop[2].fetch_add(1, Ordering::SeqCst);
                        while stop[1].load(Ordering::SeqCst) == pause {
                            std::hint::spin_loop();
                        }
                        continue;
                    }
                    if counts.report(process, base, size, &mut out) {
                        resets.fetch_add(1, Ordering::Relaxed);
                    }
                    spin(random.next() % 20_000);
                }
            })
        })
        .collect();
    let writers = HostWriters::start(race.host_writers, process, base, size);
    let mut outcome = Outcome::default();
    let mut random = Random(0x5151_5151_2468_ace1);
    let (mut snapshot, mut current) = (vec![0u8; size as usize], vec![0u8; size as usize]);
    let mut previous = vec![0u8; size as usize];
    let mut out = Vec::new();
    let deadline = Instant::now() + Duration::from_secs_f64(race.seconds);
    while Instant::now() < deadline {
        outcome.rounds += 1;
        // Read just before the reset too: the pages that change between that read and the
        // snapshot had a store in the window that F1 is about.
        outcome.errors += u64::from(!process.read(base, &mut snapshot));
        outcome.errors += u64::from(!counts.report(process, base, size, &mut out));
        let before: Vec<u32> = counts
            .pages
            .iter()
            .map(|count| count.load(Ordering::SeqCst))
            .collect();
        if race.variant != Variant::ReadFirst {
            std::mem::swap(&mut previous, &mut snapshot);
            outcome.errors += u64::from(!process.read(base, &mut snapshot));
            outcome.window += (0..pages)
                .filter(|page| {
                    let span = page * PAGE..(page + 1) * PAGE;
                    previous[span.clone()] != snapshot[span]
                })
                .count() as u64;
        }
        for step in 0..(random.next() % 4) {
            spin(random.next() % 50_000);
            if race.trim_every > 0 && random.next().is_multiple_of(race.trim_every) {
                outcome.trims += u64::from(process.trim());
            }
            if race.variant == Variant::DropReport && step == 0 {
                let _ = process.watch(base, size as usize, true, &mut out);
                continue;
            }
            outcome.errors += u64::from(!counts.report(process, base, size, &mut out));
        }
        guest.control.stop_writers();
        writers.stop();
        let park = race.variant == Variant::Unlocked;
        if park {
            stop[2].store(0, Ordering::SeqCst);
            stop[1].fetch_add(1, Ordering::SeqCst);
            while (stop[2].load(Ordering::SeqCst) as usize) < race.resetters {
                std::hint::spin_loop();
            }
        }
        outcome.errors += u64::from(!counts.report(process, base, size, &mut out));
        outcome.errors += u64::from(!process.read(base, &mut current));
        for (page, &count) in before.iter().enumerate() {
            let span = page * PAGE..(page + 1) * PAGE;
            let changed = snapshot[span.clone()] != current[span];
            let flagged = counts.pages[page].load(Ordering::SeqCst) != count;
            outcome.changed += u64::from(changed);
            outcome.flagged += u64::from(flagged);
            outcome.misses += u64::from(changed && !flagged);
        }
        if park {
            stop[1].fetch_add(1, Ordering::SeqCst);
        }
        writers.resume();
        guest.control.start_writers();
    }
    stop[0].store(1, Ordering::SeqCst);
    stop[1].fetch_add(2, Ordering::SeqCst);
    for resetter in resetters {
        let _ = resetter.join();
    }
    outcome.host_writes = writers.finish();
    outcome.stores = guest.stores();
    outcome.reports = resets.load(Ordering::Relaxed) + outcome.rounds;
    Ok(outcome)
}

pub fn spin(count: u64) {
    for _ in 0..count {
        std::hint::spin_loop();
    }
}
