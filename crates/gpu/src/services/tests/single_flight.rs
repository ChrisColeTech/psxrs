use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::time::Duration;

use super::*;

#[test]
fn a_finished_value_is_given_without_building_again() {
    let flight = Flight::new(8);
    let (first, built) = flight.get_or_build(&1, |_| Ok::<_, ()>("one")).unwrap();
    assert!(built);
    let (again, built) = flight.get_or_build(&1, |_| Ok::<_, ()>("other")).unwrap();
    assert!(!built);
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(*flight.ready(&1).unwrap(), "one");
}

#[test]
fn many_askers_at_once_build_once_and_share_the_value() {
    let flight = Arc::new(Flight::new(8));
    let builds = Arc::new(AtomicUsize::new(0));
    let start = Arc::new(Barrier::new(16));
    let askers: Vec<_> = (0..16)
        .map(|_| {
            let (flight, builds, start) = (flight.clone(), builds.clone(), start.clone());
            std::thread::spawn(move || {
                start.wait();
                let build = |key: &u32| {
                    builds.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(20));
                    Ok::<_, ()>(*key * 10)
                };
                flight.get_or_build(&7, build).unwrap().0
            })
        })
        .collect();
    let values: Vec<_> = askers.into_iter().map(|it| it.join().unwrap()).collect();
    assert_eq!(builds.load(Ordering::SeqCst), 1);
    assert!(values.iter().all(|value| Arc::ptr_eq(value, &values[0])));
    assert_eq!(*values[0], 70);
}

#[test]
fn a_queued_build_is_taken_by_one_side_only() {
    let flight: Flight<u32, u32> = Flight::new(8);
    assert!(flight.queue(3));
    assert!(!flight.queue(3), "queued twice");
    // An asker finds it still queued and builds it itself; the worker then finds it taken.
    let (value, built) = flight.get_or_build(&3, |_| Ok::<_, ()>(30)).unwrap();
    assert!(built);
    assert_eq!(*value, 30);
    assert!(!flight.start(&3));
    // Queued and started by a worker: the asker waits for the worker's value.
    assert!(flight.queue(4));
    assert!(flight.start(&4));
    let flight = Arc::new(flight);
    let worker = {
        let flight = flight.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            flight.done(4, 40);
        })
    };
    let (value, built) = flight.get_or_build(&4, |_| Ok::<_, ()>(0)).unwrap();
    worker.join().unwrap();
    assert!(!built, "the asker built what the worker was building");
    assert_eq!(*value, 40);
}

#[test]
fn a_failed_build_keeps_nothing_and_the_next_asker_builds() {
    let flight: Flight<u32, u32> = Flight::new(8);
    assert_eq!(
        flight.get_or_build(&5, |_| Err("refused")).unwrap_err(),
        "refused"
    );
    assert!(flight.ready(&5).is_none());
    let (value, built) = flight.get_or_build(&5, |_| Ok::<_, ()>(50)).unwrap();
    assert!(built);
    assert_eq!(*value, 50);
}

#[test]
fn a_waiter_on_a_failed_build_builds_itself() {
    let flight = Arc::new(Flight::<u32, u32>::new(8));
    assert!(flight.queue(6));
    assert!(flight.start(&6));
    let waiter = {
        let flight = flight.clone();
        std::thread::spawn(move || flight.get_or_build(&6, |_| Ok::<_, ()>(60)).unwrap())
    };
    std::thread::sleep(Duration::from_millis(30));
    flight.failed(&6);
    let (value, built) = waiter.join().unwrap();
    assert!(built);
    assert_eq!(*value, 60);
}

#[test]
fn past_the_limit_the_longest_unused_goes() {
    let flight = Flight::new(2);
    for key in [1, 2] {
        flight.get_or_build(&key, |key| Ok::<_, ()>(*key)).unwrap();
    }
    flight.ready(&1);
    flight.get_or_build(&3, |key| Ok::<_, ()>(*key)).unwrap();
    assert!(flight.ready(&2).is_none());
    assert!(flight.ready(&1).is_some() && flight.ready(&3).is_some());
    // One being built is never dropped to make room.
    assert!(flight.queue(4) && flight.start(&4));
    flight.get_or_build(&5, |key| Ok::<_, ()>(*key)).unwrap();
    flight.get_or_build(&6, |key| Ok::<_, ()>(*key)).unwrap();
    assert!(!flight.queue(4), "a build in progress was dropped");
}

/// Equal by `value` alone; `copy` says whose copy it is.
#[derive(Clone, Debug)]
struct Named {
    value: u32,
    copy: &'static str,
}

impl PartialEq for Named {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Eq for Named {}

impl std::hash::Hash for Named {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

fn held_copy(flight: &Flight<Named, u32>) -> &'static str {
    let slots = flight.lock();
    slots.held.keys().map(|it| it.copy).next().unwrap()
}

#[test]
fn the_first_asker_to_find_a_key_has_its_copy_held() {
    let named = |copy| Named { value: 7, copy };
    let flight = Flight::new(8);
    // As the boot preload does: the key read back from the store is queued and built.
    assert!(flight.queue(named("store")));
    assert!(flight.start(&named("worker")));
    flight.done(named("worker"), 70);
    assert_eq!(held_copy(&flight), "store");
    // The command thread's ask finds it; its copy is held from then on.
    assert!(!flight.queue(named("draw")));
    assert_eq!(held_copy(&flight), "draw");
    let (value, built) = flight
        .get_or_build(&named("recorder"), |_| Ok::<_, ()>(0))
        .unwrap();
    assert_eq!((*value, built, held_copy(&flight)), (70, false, "draw"));
}

/// A queued draw's one look (`pipeline_resolved.rs`): it queues a missing key once, finds
/// nothing while it is queued or built, then the finished value itself.
#[test]
fn a_look_ahead_queues_a_missing_key_once_and_then_finds_its_value() {
    let flight = Flight::new(8);
    assert!(matches!(flight.ready_or_queue(&1), (None, true)));
    assert!(
        matches!(flight.ready_or_queue(&1), (None, false)),
        "queued twice"
    );
    assert!(flight.start(&1));
    assert!(
        matches!(flight.ready_or_queue(&1), (None, false)),
        "being built"
    );
    let built = flight.done(1, "one");
    let (found, queue) = flight.ready_or_queue(&1);
    assert!(!queue && Arc::ptr_eq(&found.unwrap(), &built));
}
