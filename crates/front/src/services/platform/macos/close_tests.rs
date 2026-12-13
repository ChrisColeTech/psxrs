use super::{Duration, wait, words};
use std::cell::Cell;

const DEADLINE: Duration = Duration::from_secs(words::CLOSE_SECONDS);

#[test]
fn delayed_detach_pumps_between_polls_and_stops_on_readiness() {
    let pumps = Cell::new(0);
    let mut polls = 0;
    let result = wait(
        || {
            assert_eq!(pumps.get(), polls);
            polls += 1;
            Ok(polls == 3)
        },
        || match pumps.get() {
            0 => Duration::ZERO,
            1 => DEADLINE - Duration::from_nanos(1),
            _ => DEADLINE,
        },
        || {
            pumps.set(pumps.get() + 1);
            Ok(())
        },
    );
    assert_eq!(result, Ok(()));
    assert_eq!((polls, pumps.get()), (3, 2));
}

#[test]
fn pending_at_or_after_deadline_must_fail_without_another_event() {
    for elapsed in [DEADLINE, DEADLINE + Duration::from_nanos(1)] {
        let result = wait(|| Ok(false), || elapsed, || Err("extra pump".into()));
        assert_eq!(result, Err(words::CLOSE_TIMEOUT.into()));
    }
}

#[test]
fn confirmed_detach_needs_no_more_events_even_at_the_deadline() {
    assert_eq!(wait(|| Ok(true), || DEADLINE, || unreachable!()), Ok(()));
}

#[test]
fn host_error_after_a_pending_poll_is_preserved() {
    let mut replies = [Ok(false), Err("detach failed".into())].into_iter();
    let result = wait(|| replies.next().unwrap(), || Duration::ZERO, || Ok(()));
    assert_eq!(result, Err("detach failed".into()));
}

#[test]
fn pump_error_cannot_be_mistaken_for_detachment() {
    let error = "event failed".to_owned();
    let result = wait(|| Ok(false), || Duration::ZERO, || Err(error.clone()));
    assert_eq!(result, Err(error));
}
