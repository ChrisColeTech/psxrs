//! A condition destroyed once nobody is blocked on it, while the threads it woke have not run yet.

use super::*;

const COND: u64 = 0x1008;
const MUTEX: u64 = 0x1000;
const INVALID: u64 = 0x8002_0016;

/// A mutex, a condition, and thread 2 in a wait on it. A thread is one of the condition's waiters
/// only once it sleeps, since it keeps the state lock until then.
fn waiting(nid: &'static str) -> (Fixture, Receiver<Answer>) {
    let fixture = Fixture::new();
    fixture.ok(1, MUTEX_INIT, &[MUTEX, 0]);
    fixture.ok(1, COND_INIT, &[COND, 0]);
    let waiter = fixture.start(move |f| {
        f.ok(2, LOCK, &[MUTEX]);
        f.call(2, nid, &[COND, MUTEX, LONG])
    });
    let end = Instant::now() + BOUND;
    while waiters(&fixture) == 0 {
        assert!(Instant::now() < end, "nobody waits");
        std::thread::sleep(Duration::from_millis(1));
    }
    (fixture, waiter)
}

/// How many threads wait on the only condition there is.
fn waiters(fixture: &Fixture) -> usize {
    let values = objects(&fixture.1, "test").unwrap();
    let counts = values.conditions.values().map(|object| object.waiters());
    counts.sum()
}

/// The signal or broadcast has happened, and the host has not woken the thread yet. The title
/// destroys the condition then, and a new one is made where it was, with a waiter of its own.
#[test]
fn a_woken_waiter_does_not_need_its_condition() {
    for (nid, everyone) in [
        (COND_WAIT, false),
        (COND_WAIT, true),
        (COND_TIMEDWAIT, false),
        (COND_TIMEDWAIT, true),
    ] {
        let (fixture, waiter) = waiting(nid);
        fixture.ok(1, LOCK, &[MUTEX]);
        let mut values = objects(&fixture.1, "test").unwrap();
        let (address, object) = values.conditions.iter_mut().next().unwrap();
        let (address, wake) = (*address, Arc::clone(&object.wake));
        object.wake(everyone);
        drop(values);
        assert_eq!(fixture.call(1, COND_DESTROY, &[COND]).unwrap(), 0, "{nid}");
        assert_eq!(fixture.call(1, COND_DESTROY, &[COND]).unwrap(), INVALID);

        let mut other = Box::<ConditionObject>::default();
        let _other_waiter = other.enter();
        let mut values = objects(&fixture.1, "test").unwrap();
        assert!(values.conditions.insert(address, other).is_none());
        drop(values);
        wake.notify_all();
        fixture.ok(1, UNLOCK, &[MUTEX]);
        assert_eq!(result(&waiter, "the woken waiter").unwrap(), 0, "{nid}");
        assert_eq!(fixture.call(1, TRYLOCK, &[MUTEX]).unwrap(), BUSY);
        assert_eq!(waiters(&fixture), 1, "the other condition's is left alone");
    }
}

/// A host wake-up that nobody asked for ends no wait, and the condition is still in use.
#[test]
fn a_wake_up_without_a_signal_ends_no_wait() {
    let (fixture, waiter) = waiting(COND_WAIT);
    for _ in 0..20 {
        let before = fixture.woken();
        let values = objects(&fixture.1, "test").unwrap();
        let object = values.conditions.values().next().unwrap();
        let wake = Arc::clone(&object.wake);
        drop(values);
        wake.notify_all();
        let end = Instant::now() + BOUND;
        while fixture.woken() == before {
            assert!(Instant::now() < end, "the host did not wake it");
            std::thread::sleep(Duration::from_millis(1));
        }
        fixture.asleep(1);
        assert!(waiter.try_recv().is_err(), "the wait ended");
        let destroyed = fixture.call(1, COND_DESTROY, &[COND]).unwrap();
        assert_eq!(destroyed, INVALID, "a thread is blocked on it");
    }
    fixture.ok(1, SIGNAL, &[COND]);
    assert_eq!(result(&waiter, "the signalled waiter").unwrap(), 0);
    fixture.ok(1, COND_DESTROY, &[COND]);
}
