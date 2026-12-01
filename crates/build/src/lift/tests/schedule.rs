use super::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;

fn limits(jobs: usize, reserve: u64) -> Limits {
    Limits {
        jobs,
        reserve,
        retry: Duration::from_millis(2),
    }
}

/// A fake machine: `total` bytes free, minus what running fake compilers hold.
struct Machine {
    total: u64,
    used: AtomicU64,
    running: AtomicUsize,
    peak_running: AtomicUsize,
    peak_used: AtomicU64,
}

impl Machine {
    fn new(total: u64) -> Self {
        Machine {
            total,
            used: AtomicU64::new(0),
            running: AtomicUsize::new(0),
            peak_running: AtomicUsize::new(0),
            peak_used: AtomicU64::new(0),
        }
    }
    fn probe(&self) -> Result<u64, String> {
        Ok(self.total.saturating_sub(self.used.load(Ordering::SeqCst)))
    }
    fn compile(&self, bytes: u64) -> Result<u64, String> {
        let need = estimate(bytes);
        let used = self.used.fetch_add(need, Ordering::SeqCst) + need;
        self.peak_used.fetch_max(used, Ordering::SeqCst);
        let running = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak_running.fetch_max(running, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(3));
        self.running.fetch_sub(1, Ordering::SeqCst);
        self.used.fetch_sub(need, Ordering::SeqCst);
        Ok(bytes)
    }
}

#[test]
fn never_more_than_jobs_units_in_flight() {
    let machine = Machine::new(1 << 50);
    let units: Vec<(u64, u64)> = (0..40).map(|n| (n * MIB, n * MIB)).collect();
    let out = run(
        units,
        limits(3, 0),
        &|| machine.probe(),
        &|bytes| machine.compile(bytes),
        &|_, _| {},
    )
    .unwrap();
    assert_eq!(out.len(), 40);
    assert_eq!(machine.peak_running.load(Ordering::SeqCst), 3);
}

#[test]
fn memory_gate_keeps_the_reserve_free() {
    // 6 GiB machine, 2 GiB reserve: three 1 GiB-estimate units at most at once.
    let machine = Machine::new(6 * GIB);
    let bytes = (GIB - compile::UNIT_BASE_BYTES) / compile::UNIT_BYTES_PER_SOURCE_BYTE;
    let units: Vec<(u64, u64)> = (0..30).map(|_| (bytes, bytes)).collect();
    run(
        units,
        limits(24, 2 * GIB),
        &|| machine.probe(),
        &|bytes| machine.compile(bytes),
        &|_, _| {},
    )
    .unwrap();
    assert!(machine.peak_used.load(Ordering::SeqCst) <= 4 * GIB);
    assert!(machine.peak_running.load(Ordering::SeqCst) <= 4);
}

#[test]
fn one_unit_always_runs_when_memory_is_short() {
    let machine = Machine::new(GIB);
    let units: Vec<(u64, u64)> = (0..5).map(|_| (100 * MIB, 100 * MIB)).collect();
    let out = run(
        units,
        limits(8, 8 * GIB),
        &|| machine.probe(),
        &|bytes| machine.compile(bytes),
        &|_, _| {},
    )
    .unwrap();
    assert_eq!(out.len(), 5);
    assert_eq!(machine.peak_running.load(Ordering::SeqCst), 1);
}

#[test]
fn largest_units_start_first_and_indexes_are_kept() {
    let started = Mutex::new(Vec::new());
    let units = vec![("a", 10), ("b", 300), ("c", 20), ("d", 300), ("e", 5)];
    let mut out = run(
        units,
        limits(1, 0),
        &|| Ok(u64::MAX),
        &|name: &str| {
            started.lock().unwrap().push(name);
            Ok(name)
        },
        &|_, _| {},
    )
    .unwrap();
    assert_eq!(*started.lock().unwrap(), vec!["b", "d", "c", "a", "e"]);
    out.sort();
    assert_eq!(out, vec![(0, "a"), (1, "b"), (2, "c"), (3, "d"), (4, "e")]);
}

/// Sends when its thread ends.
struct Ended(Sender<()>);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

thread_local! {
    static ENDED: RefCell<Option<Ended>> = const { RefCell::new(None) };
}

/// Unit 0 runs until the worker whose unit failed has ended. That worker records the error
/// first, so unit 0's worker must see it and start nothing more, whatever the machine's load.
#[test]
fn no_unit_starts_after_the_first_error() {
    let started = AtomicUsize::new(0);
    let (send, ended) = channel();
    let ended = Mutex::new(ended);
    let units: Vec<(u64, u64)> = (0..50).map(|n| (n, 1000 - n)).collect();
    let error = run(
        units,
        limits(2, 0),
        &|| Ok(u64::MAX),
        &|n| {
            started.fetch_add(1, Ordering::SeqCst);
            match n {
                0 => {
                    let wait = Duration::from_secs(30);
                    ended.lock().unwrap().recv_timeout(wait).unwrap();
                    Ok(n)
                }
                1 => {
                    ENDED.set(Some(Ended(send.clone())));
                    Err(format!("unit {n} failed"))
                }
                _ => Ok(n),
            }
        },
        &|_, _| {},
    )
    .unwrap_err();
    assert_eq!(error, "unit 1 failed");
    assert_eq!(started.load(Ordering::SeqCst), 2);
}

#[test]
fn progress_counts_every_finished_unit_once() {
    let seen = Mutex::new(Vec::new());
    let units: Vec<(u64, u64)> = (0..12).map(|n| (n, n)).collect();
    run(
        units,
        limits(4, 0),
        &|| Ok(u64::MAX),
        &|n| Ok(n),
        &|done, total| seen.lock().unwrap().push((done, total)),
    )
    .unwrap();
    let seen = seen.into_inner().unwrap();
    assert_eq!(seen, (1..=12).map(|n| (n, 12)).collect::<Vec<_>>());
}

#[test]
fn a_failing_probe_fails_the_run_by_its_message() {
    let units = vec![(1u64, 1u64)];
    let error = run(
        units,
        limits(1, 0),
        &|| Err("probe broke".to_owned()),
        &|n| Ok(n),
        &|_, _| {},
    )
    .unwrap_err();
    assert_eq!(error, "probe broke");
}
