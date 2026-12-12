//! What a submission waits for and signals, unchained and chained (`Queue::chained`,
//! ISSREF item 1).

use ash::vk::{self, Handle};

use super::Parts;

fn semaphore(raw: u64) -> vk::Semaphore {
    vk::Semaphore::from_raw(raw)
}

#[test]
fn unchained_a_submission_waits_for_the_one_before_it_and_signals_its_own() {
    let (timeline, acquired, rendered) = (semaphore(1), semaphore(2), semaphore(3));
    let parts = Parts::of(
        Some(acquired),
        Some(rendered),
        (timeline, 4, 5),
        false,
        false,
    );
    assert_eq!(parts.waits, [timeline, acquired]);
    assert_eq!(parts.wait_values, [4, 0]);
    assert_eq!(parts.stages.len(), 2);
    assert_eq!(parts.signals, [timeline, rendered]);
    assert_eq!(parts.signal_values, [5, 0]);
    assert!(parts.first_waits.is_empty());
    let early = Parts::of(None, None, (timeline, 4, 5), true, false);
    assert_eq!(early.first_waits, [timeline]);
    assert_eq!(early.first_values, [4]);
    assert!(early.waits.is_empty());
}

#[test]
fn chained_it_only_signals_the_timeline_and_keeps_its_own_semaphores() {
    let (timeline, acquired, rendered) = (semaphore(1), semaphore(2), semaphore(3));
    let parts = Parts::of(
        Some(acquired),
        Some(rendered),
        (timeline, 4, 5),
        false,
        true,
    );
    assert_eq!(
        parts.waits,
        [acquired],
        "the driver orders it after the one before"
    );
    assert_eq!(parts.wait_values, [0]);
    assert_eq!(parts.signals, [timeline, rendered]);
    assert_eq!(parts.signal_values, [5, 0]);
    let early = Parts::of(None, None, (timeline, 4, 5), true, true);
    assert!(early.first_waits.is_empty() && early.first_values.is_empty());
    assert!(early.first_stages.is_empty() && early.waits.is_empty());
    assert_eq!(early.signals, [timeline]);
}
