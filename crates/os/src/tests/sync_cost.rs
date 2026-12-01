//! Opt-in (`PSXRS_UNLOCK_COST=1`, in release, alone): what an uncontended lock and unlock cost
//! through the registry while other threads are parked on other mutexes and conditions, half on
//! each, and how often those return although nothing here notified them. `busy` threads use a
//! condition variable of their own meanwhile, half notifying it and half in short waits.

use std::sync::atomic::AtomicBool;

use super::*;

const PAIRS: u32 = 20_000;
/// Above every object that the fixture's memory hands out.
const HANDLES: u64 = 0x4000_0000;

/// Ends the busy threads as it goes, also when a check fails: the scope waits for them before it
/// lets the failure out.
struct Ends<'a>(&'a AtomicBool);

impl Drop for Ends<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// The mean microseconds of a lock and of an unlock, and the parked threads' returns.
fn cost(parked: u64, busy: usize) -> (f64, f64, u64) {
    let fixture = Fixture::new();
    fixture.ok(1, MUTEX_INIT, &[0x1000, 0]);
    let mut waiting = Vec::new();
    for index in 0..parked {
        let (mutex, cond) = (HANDLES + 32 * index, HANDLES + 32 * index + 8);
        fixture.ok(1, MUTEX_INIT, &[mutex, 0]);
        fixture.ok(1, COND_INIT, &[cond, 0]);
        if index % 2 == 0 {
            fixture.ok(1, LOCK, &[mutex]);
        }
        waiting.push(fixture.start(move |f| {
            let locked = f.call(index + 2, LOCK, &[mutex]);
            if index % 2 == 0 {
                return locked;
            }
            f.call(index + 2, COND_WAIT, &[cond, mutex])
        }));
    }
    fixture.asleep(parked);
    let (end, elsewhere) = (AtomicBool::new(false), (Mutex::new(0u64), Condvar::new()));
    let (took, returned) = std::thread::scope(|scope| {
        let _ends = Ends(&end);
        for index in 0..busy {
            let (end, elsewhere) = (&end, &elsewhere);
            scope.spawn(move || {
                while !end.load(Ordering::SeqCst) {
                    let mut guard = elsewhere.0.lock().unwrap();
                    *guard += 1;
                    if index % 2 == 0 {
                        drop(guard);
                        elsewhere.1.notify_all();
                    } else {
                        let short = Duration::from_millis(2);
                        drop(elsewhere.1.wait_timeout(guard, short).unwrap());
                    }
                }
            });
        }
        std::thread::sleep(Duration::from_millis(100));
        let (mut took, mut before) = ([Duration::ZERO; 2], fixture.woken());
        for pair in 0..PAIRS + 500 {
            if pair == 500 {
                (took, before) = ([Duration::ZERO; 2], fixture.woken());
            }
            for (time, nid) in took.iter_mut().zip([LOCK, UNLOCK]) {
                let start = Instant::now();
                fixture.ok(1, nid, &[0x1000]);
                *time += start.elapsed();
            }
        }
        (took, fixture.woken() - before)
    });
    fixture.1.stop();
    for (index, waiter) in waiting.iter().enumerate() {
        result(waiter, &format!("parked thread {index}")).unwrap_err();
    }
    let mean = |time: Duration| time.as_secs_f64() * 1e6 / f64::from(PAIRS);
    (mean(took[0]), mean(took[1]), returned)
}

#[test]
fn an_unlock_with_threads_parked_elsewhere() {
    if std::env::var_os("PSXRS_UNLOCK_COST").is_none() {
        return;
    }
    for round in 1..=3 {
        for busy in [0, 4] {
            for parked in [0, 1, 10, 70] {
                let (lock, unlock, returned) = cost(parked, busy);
                println!(
                    "round {round} busy {busy} parked {parked:2}: lock {lock:.2} us, \
                     unlock {unlock:.2} us, {returned} returns"
                );
            }
        }
    }
}
