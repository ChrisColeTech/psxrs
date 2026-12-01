#![allow(clippy::expect_used)]

mod support;

use std::time::{Duration, Instant};

use support::{fixture_memory, fixture_registry, query};

const MUTEX_INIT: &str = "cmo1RIYva9o";
const MUTEX_LOCK: &str = "9UK1vLZQft4";
const MUTEX_UNLOCK: &str = "tn3VlD0hG60";
const COND_INIT: &str = "2Tb92quprl0";
const COND_TIMEDWAIT: &str = "BmMjYxmew1w";
const TIMED_OUT: u64 = 0x8002_003c;
const NOT_PERMITTED: u64 = 0x8002_0001;

/// A timed wait nobody signals ends after its microseconds with ETIMEDOUT and the mutex held
/// again (the unlock that follows succeeds, a second one does not); a mutex the caller does
/// not hold is refused at once, as in the untimed wait.
#[test]
fn a_timed_wait_ends_with_etimedout_and_the_mutex_held() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    assert_eq!(call(MUTEX_INIT, vec![0x1000, 0]), 0);
    assert_eq!(call(COND_INIT, vec![0x1008, 0]), 0);
    assert_eq!(
        call(COND_TIMEDWAIT, vec![0x1008, 0x1000, 1_000]),
        NOT_PERMITTED
    );
    assert_eq!(call(MUTEX_LOCK, vec![0x1000]), 0);
    let started = Instant::now();
    assert_eq!(
        call(COND_TIMEDWAIT, vec![0x1008, 0x1000, 30_000]),
        TIMED_OUT
    );
    let waited = started.elapsed();
    assert!(waited >= Duration::from_millis(30), "{waited:?}");
    assert!(waited < Duration::from_secs(5), "{waited:?}");
    assert_eq!(call(MUTEX_UNLOCK, vec![0x1000]), 0);
    assert_ne!(call(MUTEX_UNLOCK, vec![0x1000]), 0);
}
