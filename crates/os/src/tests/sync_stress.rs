//! Many threads, mutexes and conditions at once; mutexes destroyed and made again under their
//! waiters; and the stop. Each is bounded, and names what did not end.

use std::sync::atomic::AtomicI64;

use super::*;
use crate::startup_attributes::read_pointer;

const THREADS: u64 = 12;
const ROUNDS: u64 = 400;
/// Mutex handles (by type 1 to 4: error-checking, recursive, normal, adaptive) and the queue's.
const MUTEXES: [u64; 4] = [0x2000, 0x2008, 0x2010, 0x2018];
const QUEUE: u64 = 0x3000;
const FILLED: u64 = 0x3008;
const ATTRIBUTE: u64 = 0x900;

/// Takes `mutex` in one of three ways, and says so when a wait for it did not end in its time.
fn take(fixture: &Fixture, thread: u64, mutex: u64, way: u64) {
    let end = Instant::now() + BOUND;
    loop {
        let answer = match way % 3 {
            0 => fixture.call(thread, LOCK, &[mutex]),
            1 => fixture.call(thread, TRYLOCK, &[mutex]),
            _ => fixture.call(thread, TIMEDLOCK, &[mutex, 500]),
        };
        match answer.unwrap() {
            0 => return,
            BUSY | TIMED_OUT if !way.is_multiple_of(3) => std::thread::yield_now(),
            other => panic!("thread {thread} on {mutex:#x}: {other:#x}"),
        }
        assert!(
            Instant::now() < end,
            "thread {thread} starved on {mutex:#x}"
        );
    }
}

/// Mutual exclusion on every type of mutex, and a queue whose items are each signalled or
/// broadcast once and taken once. A lost wake-up leaves a consumer asleep for ever.
#[test]
fn threads_exclude_each_other_and_no_wake_up_is_lost() {
    let fixture = Fixture::new();
    fixture.ok(1, "F8bUHwAG284", &[ATTRIBUTE]);
    for (kind, mutex) in (1..).zip(MUTEXES) {
        fixture.ok(1, "iMp8QpE+XO4", &[ATTRIBUTE, kind]);
        fixture.ok(1, MUTEX_INIT, &[mutex, ATTRIBUTE]);
    }
    fixture.ok(1, MUTEX_INIT, &[QUEUE, 0]);
    fixture.ok(1, COND_INIT, &[FILLED, 0]);
    let inside: Arc<[AtomicI64; 4]> = Arc::default();
    let items = Arc::new(AtomicI64::new(0));
    let mut results = Vec::new();
    for thread in 2..THREADS + 2 {
        let (inside, items) = (Arc::clone(&inside), Arc::clone(&items));
        results.push(fixture.start(move |f| {
            let produces = thread % 2 == 0;
            for round in 0..ROUNDS {
                let which = ((thread + round) % 4) as usize;
                let mutex = MUTEXES[which];
                take(f, thread, mutex, thread + round / 4);
                assert_eq!(inside[which].fetch_add(1, Ordering::SeqCst), 0);
                if which == 1 {
                    f.ok(thread, LOCK, &[mutex]);
                    f.ok(thread, UNLOCK, &[mutex]);
                }
                assert_eq!(inside[which].fetch_sub(1, Ordering::SeqCst), 1);
                f.ok(thread, UNLOCK, &[mutex]);
                f.ok(thread, LOCK, &[QUEUE]);
                if produces {
                    items.fetch_add(1, Ordering::SeqCst);
                    let wake = if round % 5 == 0 { BROADCAST } else { SIGNAL };
                    f.ok(thread, wake, &[FILLED]);
                }
                while !produces && items.load(Ordering::SeqCst) == 0 {
                    // One kind of wait for each consumer, so an untimed one is never rescued by
                    // its own time running out.
                    let answer = match thread % 4 {
                        1 => f.call(thread, COND_WAIT, &[FILLED, QUEUE]),
                        _ => f.call(thread, COND_TIMEDWAIT, &[FILLED, QUEUE, 2000]),
                    };
                    assert!(matches!(answer, Ok(0 | TIMED_OUT)), "{answer:?}");
                }
                if !produces {
                    assert!(items.fetch_sub(1, Ordering::SeqCst) > 0);
                }
                f.ok(thread, UNLOCK, &[QUEUE]);
            }
        }));
    }
    for (thread, ended) in (2..).zip(&results) {
        result(ended, &format!("thread {thread}"));
    }
    assert_eq!(items.load(Ordering::SeqCst), 0);
}

/// A mutex is freed, destroyed and made again (usually at the same address) while a thread is
/// waking up for it: that thread ends each time, with the mutex or without.
#[test]
fn a_waiter_outlives_its_mutex_and_one_made_again_in_its_place() {
    let fixture = Fixture::new();
    fixture.ok(1, MUTEX_INIT, &[0x1000, 0]);
    let mut again = 0;
    for round in 0..300 {
        fixture.ok(1, LOCK, &[0x1000]);
        let handle = read_pointer(&ThreadArgs(1, &[], &fixture.2), 0x1000).unwrap();
        let waiter = fixture.start(|f| {
            let answer = f.call(2, LOCK, &[0x1000]).unwrap();
            // It may hold the new mutex, or the old one, whose handle is then still there.
            if answer == 0 {
                f.ok(2, UNLOCK, &[0x1000]);
            }
            answer
        });
        fixture.asleep(1);
        fixture.ok(1, UNLOCK, &[0x1000]);
        if fixture.call(1, DESTROY, &[0x1000]).unwrap() == 0 {
            fixture.ok(1, MUTEX_INIT, &[0x1000, 0]);
            let new = read_pointer(&ThreadArgs(1, &[], &fixture.2), 0x1000).unwrap();
            again += u64::from(new == handle);
        }
        let answer = result(&waiter, &format!("round {round}'s waiter"));
        assert!(matches!(answer, 0 | INVALID), "{answer:#x}");
    }
    println!("{again} of 300 mutexes were made again at the same address");
}

/// A condition that is waited on is not destroyed, and its waiter is still woken.
#[test]
fn a_condition_with_a_waiter_stays() {
    let fixture = Fixture::new();
    fixture.ok(1, MUTEX_INIT, &[0x1000, 0]);
    fixture.ok(1, COND_INIT, &[0x1008, 0]);
    let waiter = fixture.start(|f| {
        f.ok(2, LOCK, &[0x1000]);
        f.call(2, COND_WAIT, &[0x1008, 0x1000])
    });
    fixture.asleep(1);
    assert_eq!(fixture.call(1, COND_DESTROY, &[0x1008]).unwrap(), INVALID);
    fixture.ok(1, SIGNAL, &[0x1008]);
    assert_eq!(result(&waiter, "the waiter").unwrap(), 0);
    fixture.ok(1, COND_DESTROY, &[0x1008]);
}

/// A stop made between an untimed waiter's look at the flag and its sleep still ends the wait.
/// The pause holds the waiter there. A stop that did not take the state lock was over by then,
/// and the waiter slept for ever.
#[test]
fn a_stop_is_not_missed_by_a_waiter_about_to_sleep() {
    let name = "stress::a_stop_is_not_missed_by_a_waiter_about_to_sleep";
    probe::alone(name, a_stop_as_a_waiter_goes_to_sleep);
}

fn a_stop_as_a_waiter_goes_to_sleep() {
    let fixture = Fixture::new();
    fixture.ok(1, MUTEX_INIT, &[0x1000, 0]);
    fixture.ok(1, LOCK, &[0x1000]);
    let ((here, reached), (go, let_go)) = (channel(), channel());
    *fixture.1.probe.pause.lock().unwrap() = Some((here, let_go));
    let waiter = fixture.start(|f| f.call(2, LOCK, &[0x1000]));
    result(&reached, "the way to the pause");
    let stop = fixture.start(|f| f.1.stop());
    // Long enough for a stop that does not wait for the waiter; this one is waiting for it.
    let _ = stop.recv_timeout(Duration::from_millis(500));
    go.send(()).unwrap();
    let error = result(&waiter, "the waiter that was about to sleep").unwrap_err();
    assert_eq!(error.kind, LIFECYCLE_STOP, "{error}");
}

/// Every kind of wait ends at a stop, also one that begins as the stop is made.
#[test]
fn a_stop_ends_every_wait_whenever_it_began() {
    for round in 0..200 {
        let fixture = Fixture::new();
        for mutex in [0x1000, 0x1010, 0x1020] {
            fixture.ok(1, MUTEX_INIT, &[mutex, 0]);
        }
        fixture.ok(1, COND_INIT, &[0x1030, 0]);
        fixture.ok(1, LOCK, &[0x1000]);
        let waits = [
            fixture.start(|f| f.call(2, LOCK, &[0x1000])),
            fixture.start(|f| f.call(3, TIMEDLOCK, &[0x1000, LONG])),
            fixture.start(|f| {
                f.ok(4, LOCK, &[0x1010]);
                f.call(4, COND_WAIT, &[0x1030, 0x1010])
            }),
            fixture.start(|f| {
                f.ok(5, LOCK, &[0x1020]);
                f.call(5, COND_TIMEDWAIT, &[0x1030, 0x1020, LONG])
            }),
        ];
        if round % 2 == 0 {
            fixture.asleep(2);
        }
        fixture.1.stop();
        for (kind, wait) in waits.iter().enumerate() {
            let error = result(wait, &format!("round {round}, wait {kind}")).unwrap_err();
            assert_eq!(error.kind, LIFECYCLE_STOP, "{error}");
        }
    }
}
