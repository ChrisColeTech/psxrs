use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::{LIFECYCLE_STOP, RegistryError};

use crate::title::*;

const LIMIT: Duration = Duration::from_secs(20);
/// Long enough that a load that does not wait has answered.
const SHORT: Duration = Duration::from_millis(300);

/// A title whose start of A says that it runs, and then waits for what it is to answer.
fn held(name: &str) -> (Arc<Title>, Receiver<()>, Sender<Result<u64, RegistryError>>) {
    let (running, started) = channel();
    let (finish, answer) = channel();
    let ends = Mutex::new((running, answer));
    let title = Title::new(name, move |_, _, _| {
        let ends = ends.lock().expect("ends");
        ends.0.send(()).expect("started");
        ends.1.recv_timeout(LIMIT).expect("told to end")
    });
    (title, started, finish)
}

type Answer = Receiver<Result<u64, RegistryError>>;

fn load_on(title: &Arc<Title>, thread: u64) -> Answer {
    let (send, answer) = channel();
    let title = Arc::clone(title);
    std::thread::spawn(move || send.send(title.load(thread, PATH_A)));
    answer
}

#[test]
fn a_second_load_waits_for_the_start_and_does_not_start_it_again() {
    let (title, started, finish) = held("second");
    let first = load_on(&title, MAIN);
    started.recv_timeout(LIMIT).expect("the start runs");
    let second = load_on(&title, title.create_thread());
    assert!(second.recv_timeout(SHORT).is_err(), "it answered early");
    finish.send(Ok(0)).expect("end");
    assert_eq!(first.recv_timeout(LIMIT), Ok(Ok(A)));
    assert_eq!(second.recv_timeout(LIMIT), Ok(Ok(A)));
    assert_eq!(title.starts(), [A_START]);
    // each load is one reference
    assert_eq!(title.call(MAIN, STOP, &[A, 0, 0, 0, 0, 0]), Ok(0));
    assert_eq!(title.starts(), [A_START]);
}

#[test]
fn a_start_that_does_not_come_back_stops_the_loads_that_wait_for_it() {
    let (title, started, finish) = held("failed");
    let first = load_on(&title, MAIN);
    started.recv_timeout(LIMIT).expect("the start runs");
    let second = load_on(&title, title.create_thread());
    assert!(second.recv_timeout(SHORT).is_err(), "it answered early");
    let failure = RegistryError::new("test", "start", "the guest stopped");
    finish.send(Err(failure.clone())).expect("end");
    assert_eq!(first.recv_timeout(LIMIT), Ok(Err(failure)));
    let error = second.recv_timeout(LIMIT).expect("answer");
    let error = error.expect_err("never loaded").to_string();
    assert!(error.contains("its start failed"), "{error}");
    assert!(!title.reported());
    let error = title.load(MAIN, PATH_A).expect_err("still failed");
    assert!(error.to_string().contains("its start failed"), "{error}");
}

#[test]
fn the_end_of_the_run_ends_a_wait() {
    let (title, started, finish) = held("stopped");
    let first = load_on(&title, MAIN);
    started.recv_timeout(LIMIT).expect("the start runs");
    let second = load_on(&title, title.create_thread());
    assert!(second.recv_timeout(SHORT).is_err(), "it answered early");
    title.registry.stop_lifecycle();
    let error = second.recv_timeout(LIMIT).expect("answer");
    assert_eq!(error.expect_err("stopped").kind, LIFECYCLE_STOP);
    finish.send(Ok(0)).expect("end");
    assert_eq!(first.recv_timeout(LIMIT), Ok(Ok(A)));
}

/// Whether the thread that runs the start, or any other the title did not make, loads it.
#[test]
fn a_load_from_an_unknown_thread_during_the_start_stops_by_name() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let errors = Arc::clone(&seen);
    let title = Title::new("itself", move |title, thread, _| {
        let mut errors = errors.lock().expect("errors");
        for caller in [thread, 4000] {
            let error = title.load(caller, PATH_A).expect_err("not settled");
            errors.push(error.to_string());
        }
        Ok(0)
    });
    assert_eq!(title.load(MAIN, PATH_A), Ok(A));
    let errors = seen.lock().expect("errors");
    assert_eq!(errors.len(), 2);
    for error in errors.iter() {
        assert!(error.contains("/app0/Media/a.prx"), "{error}");
        assert!(
            error.contains("FUNCTION guest call does not say"),
            "{error}"
        );
    }
    assert_eq!(title.starts(), [A_START]);
}

/// Each waits for the other for ever unless one of the loads stops.
#[test]
fn two_modules_whose_starts_load_each_other_stop_by_name() {
    let seen = Arc::new(Mutex::new(None));
    let error = Arc::clone(&seen);
    let title = Title::new("cycle", move |title, thread, entry| {
        if entry == A_START {
            return title.load(thread, PATH_B);
        }
        let stopped = title.load(thread, PATH_A).expect_err("the cycle");
        *error.lock().expect("error") = Some(stopped.clone());
        Err(stopped)
    });
    let (send, answer) = channel();
    let loading = Arc::clone(&title);
    std::thread::spawn(move || send.send(loading.load(MAIN, PATH_A)));
    let outer = answer.recv_timeout(LIMIT).expect("no wait for ever");
    let stopped = seen.lock().expect("error").clone().expect("stopped");
    assert!(
        stopped.to_string().contains("it is still starting"),
        "{stopped}"
    );
    assert_eq!(outer, Err(stopped), "the run ends with that stop");
    assert_eq!(title.starts(), [A_START, B_START]);
}
