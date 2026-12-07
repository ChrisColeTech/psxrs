//! The diagnostic's wait after a skip. With no device. The flag is a process global, so one test
//! holds every step in order.

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::{SHORT_LIMIT, forgiven, limit};
use crate::model::Error;

const LABEL: u64 = 0x10_0427_cd40;
const NORMAL: Duration = Duration::from_secs(5);

fn timed_out() -> Result<(), Error> {
    Err(format!("a wait on {LABEL:#x} was not met in 5 s; the value is 0x0").into())
}

#[test]
fn a_wait_runs_out_only_as_the_consequence_of_a_skip() {
    // Nothing skipped: the full limit, and the time-out stops the run.
    assert_eq!(limit(LABEL, NORMAL), NORMAL);
    assert!(forgiven(LABEL, timed_out()).is_err());
    // After a skip: a short limit, then a time-out is passed, and the label isn't waited for again.
    super::SKIPPED_ANY.store(true, Ordering::Relaxed);
    assert_eq!(limit(LABEL, NORMAL), SHORT_LIMIT);
    assert!(forgiven(LABEL, timed_out()).is_ok());
    assert_eq!(limit(LABEL, NORMAL), Duration::ZERO);
    // Any other failure still stops, and a wait that was met stays met.
    let other = Err(Error::from("a guest read failed".to_owned()));
    assert!(forgiven(LABEL + 4, other).is_err());
    assert!(forgiven(LABEL + 4, Ok(())).is_ok());
    super::SKIPPED_ANY.store(false, Ordering::Relaxed);
}
