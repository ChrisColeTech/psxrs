#![allow(clippy::expect_used)]

//! The timed reader-writer lock calls: a relative timeout in microseconds, ETIMEDOUT when it
//! passes with the lock held the other way, the lock when it is free (rps5e
//! `pthread/sync.rs:1604-1615`, PS4Recomp's kernel thread test).

#[allow(dead_code)]
mod support;

use std::time::{Duration, Instant};

use support::{fixture_memory, fixture_registry, query};

const INIT: &str = "6ULAa0fq4jA";
const READ: &str = "Ox9i0c7L5w0";
const UNLOCK: &str = "+L98PIbGttk";
const TIMED_READ: &str = "iPtZRWICjrM";
const TIMED_WRITE: &str = "adh--6nIqTk";
const TIMED_OUT: u64 = 0x8002_003c;
const LOCK: u64 = 0x1000;

#[test]
fn timed_locks_give_up_after_their_microseconds() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    let call = |nid, integers| query(&registry, "libkernel", nid, integers, &memory);
    assert_eq!(call(INIT, vec![LOCK, 0]), 0);
    assert_eq!(call(READ, vec![LOCK]), 0);
    assert_eq!(call(TIMED_READ, vec![LOCK, 1000]), 0, "readers share");
    let started = Instant::now();
    assert_eq!(call(TIMED_WRITE, vec![LOCK, 20_000]), TIMED_OUT);
    assert!(
        started.elapsed() >= Duration::from_millis(20),
        "waited its time"
    );
    assert_eq!(
        call(TIMED_WRITE, vec![LOCK, 0]),
        TIMED_OUT,
        "no time at all"
    );
    assert_eq!(call(UNLOCK, vec![LOCK]), 0);
    assert_eq!(call(UNLOCK, vec![LOCK]), 0);
    assert_eq!(call(TIMED_WRITE, vec![LOCK, 1000]), 0, "free");
    assert_eq!(call(TIMED_READ, vec![LOCK, 1000]), TIMED_OUT);
}
