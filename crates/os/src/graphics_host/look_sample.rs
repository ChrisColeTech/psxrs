//! Exclusive substeps of one sampled outer GPU look on this thread. Only the owner
//! starts a sample. Nested spans subtract already charged child time, including repeats.
use std::cell::{Cell, RefCell};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::Instant;

#[derive(Clone, Copy)]
pub enum Part {
    Ordered,
    Tracker,
    Lock,
    Contended,
    Empty,
    Written,
    Protect,
    Retire,
    Group,
    Record,
}

pub const PARTS: usize = Part::Record as usize + 1;

#[derive(Default)]
pub struct Sample {
    pub calls: [u64; PARTS],
    pub ns: [u64; PARTS],
    total: u64,
}

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static CURRENT: RefCell<Sample> = RefCell::default();
}

pub fn begin() {
    ACTIVE.set(true);
}

pub fn end() -> Sample {
    ACTIVE.set(false);
    CURRENT.take()
}

#[inline]
pub fn time<T>(part: Part, work: impl FnOnce() -> T) -> T {
    if !ACTIVE.get() {
        return work();
    }
    timed(|| (part, work()))
}

fn timed<T>(work: impl FnOnce() -> (Part, T)) -> T {
    let before = CURRENT.with_borrow(|s| s.total);
    let start = Instant::now();
    let (part, result) = work();
    let ns = start.elapsed().as_nanos() as u64;
    CURRENT.with_borrow_mut(|s| {
        let own = ns.saturating_sub(s.total - before);
        s.calls[part as usize] += 1;
        s.ns[part as usize] += own;
        s.total += own;
    });
    result
}

/// Acquire the same mutex even if poisoned. Only sampled acquisitions test contention.
#[inline]
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    let acquire = || mutex.lock().unwrap_or_else(PoisonError::into_inner);
    if !ACTIVE.get() {
        return acquire();
    }
    timed(|| match mutex.try_lock() {
        Ok(guard) => (Part::Lock, guard),
        Err(TryLockError::Poisoned(e)) => (Part::Lock, e.into_inner()),
        Err(TryLockError::WouldBlock) => (Part::Contended, acquire()),
    })
}

/// Count actual backend calls by outcome, including one per union in a batch.
#[inline]
pub fn query(
    written: &mut Vec<u64>,
    work: impl FnOnce(&mut Vec<u64>) -> Result<(), String>,
) -> Result<(), String> {
    if !ACTIVE.get() {
        return work(written);
    }
    timed(|| {
        let result = work(written);
        let part = if result.is_ok() && written.is_empty() {
            Part::Empty
        } else {
            Part::Written
        };
        (part, result)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_and_cross_thread_looks_do_not_duplicate_time() {
        let mutex = Mutex::new(7);
        begin();
        time(Part::Ordered, || {
            time(Part::Tracker, || {
                let _held = lock(&mutex);
                query(&mut vec![], |_| Ok(())).unwrap();
                let bad = query(&mut vec![], |_| Err("failed".into()));
                assert_eq!(bad.unwrap_err(), "failed");
                std::thread::spawn(|| time(Part::Tracker, || ()))
                    .join()
                    .unwrap();
            });
        });
        let s = end();
        assert_eq!(s.calls, [1, 1, 1, 0, 1, 1, 0, 0, 0, 0]);
        assert_eq!(s.ns.iter().sum::<u64>(), s.total);
        assert_eq!(end().calls, [0; PARTS]);
    }
}
