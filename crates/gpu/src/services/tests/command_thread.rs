#![allow(clippy::expect_used)]
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::RegistryError;

use super::{CommandThread, Job};

fn job(work: impl FnOnce() -> Result<(), RegistryError> + Send + 'static) -> Job {
    Box::new(work)
}

fn failure(detail: &str) -> RegistryError {
    RegistryError::new("test", "job", detail)
}

/// Jobs run in the order they were queued, off the caller's thread.
#[test]
fn jobs_run_in_order_on_the_thread() {
    let thread = Arc::new(CommandThread::new().expect("thread"));
    let seen = Arc::new(Mutex::new(Vec::new()));
    for number in 0..50 {
        let (seen, on) = (Arc::clone(&seen), Arc::clone(&thread));
        thread
            .push(job(move || {
                assert!(on.on_thread());
                seen.lock().expect("seen").push(number);
                Ok(())
            }))
            .expect("queued");
    }
    thread.drain().expect("drained");
    assert_eq!(*seen.lock().expect("seen"), (0..50).collect::<Vec<_>>());
    assert!(!thread.on_thread());
}

/// A job queued from a job runs at once, inside it, as a PS5 flip callback does.
#[test]
fn a_call_on_the_thread_runs_inline() {
    let thread = Arc::new(CommandThread::new().expect("thread"));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (outer, inner, on) = (Arc::clone(&seen), Arc::clone(&seen), Arc::clone(&thread));
    thread
        .push(job(move || {
            outer.lock().expect("seen").push("before");
            on.push(job(move || {
                inner.lock().expect("seen").push("inline");
                Ok(())
            }))?;
            on.wait_ahead(0)?;
            on.drain()?;
            outer.lock().expect("seen").push("after");
            Ok(())
        }))
        .expect("queued");
    thread.drain().expect("drained");
    assert_eq!(*seen.lock().expect("seen"), ["before", "inline", "after"]);
}

/// A drain waits for the jobs queued before it, not for a queue that is never empty: a title
/// keeps submitting frames while a host thread waits for the GPU (GTA VI's AMM unmaps).
#[test]
fn a_drain_ends_while_frames_keep_coming() {
    let thread = Arc::new(CommandThread::new().expect("thread"));
    let (first, ran) = (Arc::new(Mutex::new(false)), Arc::clone(&thread));
    let marked = Arc::clone(&first);
    thread
        .push(job(move || {
            *marked.lock().expect("first") = true;
            Ok(())
        }))
        .expect("queued");
    let feeding = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let (feeder, on) = (Arc::clone(&feeding), Arc::clone(&thread));
    let fed = std::thread::spawn(move || {
        while feeder.load(std::sync::atomic::Ordering::Relaxed) {
            let frame = job(|| {
                std::thread::sleep(Duration::from_millis(2));
                Ok(())
            });
            on.push_frame(frame).expect("frame");
            on.wait_ahead(2).expect("ahead");
        }
    });
    std::thread::sleep(Duration::from_millis(20));
    let (done, drained) = mpsc::channel();
    std::thread::spawn(move || done.send(ran.drain()).expect("sent"));
    let answer = drained.recv_timeout(Duration::from_secs(5));
    feeding.store(false, std::sync::atomic::Ordering::Relaxed);
    fed.join().expect("fed");
    answer.expect("the drain ended").expect("drained");
    assert!(*first.lock().expect("first"));
}

/// The guest is held while more frames than it allows are queued, and goes on as the thread
/// ends them.
#[test]
fn wait_ahead_holds_until_frames_end() {
    let thread = Arc::new(CommandThread::new().expect("thread"));
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    thread
        .push_frame(job(move || {
            gate.lock().expect("gate").recv().expect("released");
            Ok(())
        }))
        .expect("first frame");
    thread.push_frame(job(|| Ok(()))).expect("second frame");
    thread.wait_ahead(2).expect("two may be ahead");
    let waiting = Arc::clone(&thread);
    let (done, waited) = mpsc::channel();
    std::thread::spawn(move || done.send(waiting.wait_ahead(1)).expect("sent"));
    assert!(waited.recv_timeout(Duration::from_millis(100)).is_err());
    release.send(()).expect("release");
    let answer = waited.recv_timeout(Duration::from_secs(5)).expect("waited");
    answer.expect("one or none ahead");
}

/// A guest that spins on a label makes no next call: the hook is told of the first failure
/// when it happens (once), and a hook set after it is told at once.
#[test]
fn the_failure_hook_is_told_without_a_next_call() {
    let thread = CommandThread::new().expect("thread");
    let (tell, told) = mpsc::channel();
    let tell = Mutex::new(tell);
    thread.on_failure(Box::new(move |error| {
        let _ = tell.lock().expect("sender").send(error.detail.clone());
    }));
    thread
        .push(job(|| Err(failure("primitive type 6"))))
        .expect("queued");
    thread.push(job(|| Err(failure("second")))).ok();
    let first = told.recv_timeout(Duration::from_secs(5)).expect("told");
    assert_eq!(first, "primitive type 6");
    assert!(
        told.recv_timeout(Duration::from_millis(100)).is_err(),
        "only the first"
    );
    let (late, heard) = mpsc::channel();
    let late = Mutex::new(late);
    thread.on_failure(Box::new(move |error| {
        let _ = late.lock().expect("sender").send(error.detail.clone());
    }));
    assert_eq!(heard.try_recv().expect("at once"), "primitive type 6");
}

/// The first failure is kept: queued jobs after it are dropped, and every later call answers
/// it.
#[test]
fn the_first_failure_is_answered_later() {
    let thread = CommandThread::new().expect("thread");
    let ran = Arc::new(Mutex::new(Vec::new()));
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    thread
        .push(job(move || {
            gate.lock().expect("gate").recv().expect("released");
            Err(failure("first"))
        }))
        .expect("queued");
    for number in 0..3 {
        let ran = Arc::clone(&ran);
        thread
            .push(job(move || {
                ran.lock().expect("ran").push(number);
                Err(failure("later"))
            }))
            .expect("queued");
    }
    release.send(()).expect("release");
    assert_eq!(thread.drain(), Err(failure("first")));
    assert_eq!(thread.push(job(|| Ok(()))), Err(failure("first")));
    assert_eq!(thread.wait_ahead(5), Err(failure("first")));
    assert!(ran.lock().expect("ran").is_empty());
}

/// Stopping drops what is queued, waits for the running job, and refuses more as a stop.
#[test]
fn stop_drops_queued_jobs() {
    let thread = CommandThread::new().expect("thread");
    let ran = Arc::new(Mutex::new(0));
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let (started, running) = mpsc::channel();
    let first = Arc::clone(&ran);
    thread
        .push(job(move || {
            started.send(()).expect("started");
            gate.lock().expect("gate").recv().expect("released");
            *first.lock().expect("ran") += 1;
            Ok(())
        }))
        .expect("queued");
    let second = Arc::clone(&ran);
    thread
        .push_frame(job(move || {
            *second.lock().expect("ran") += 10;
            Ok(())
        }))
        .expect("queued");
    running.recv().expect("running");
    let stopping = std::thread::spawn(move || {
        thread.stop();
        thread
    });
    std::thread::sleep(Duration::from_millis(50));
    release.send(()).expect("release");
    let thread = stopping.join().expect("stopped");
    assert_eq!(*ran.lock().expect("ran"), 1);
    let refused = thread.push(job(|| Ok(()))).expect_err("stopped");
    assert_eq!(refused.kind, os::LIFECYCLE_STOP);
    assert_eq!(
        thread.wait_ahead(0).map_err(|it| it.kind),
        Err(os::LIFECYCLE_STOP)
    );
}

/// The idle work runs after the last queued job, before a drain sees that job ended.
#[test]
fn the_idle_work_runs_when_the_queue_runs_dry_before_the_drain_returns() {
    let thread = CommandThread::new().expect("thread");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let idle_seen = Arc::clone(&seen);
    thread.on_idle(Box::new(move || {
        idle_seen.lock().expect("seen").push("idle");
        Ok(())
    }));
    let (release, gate) = mpsc::channel::<()>();
    let first = Arc::clone(&seen);
    thread
        .push(job(move || {
            gate.recv().expect("gate");
            first.lock().expect("seen").push("first");
            Ok(())
        }))
        .expect("queued");
    let second = Arc::clone(&seen);
    let push = move || {
        second.lock().expect("seen").push("second");
        Ok(())
    };
    thread.push(job(push)).expect("queued");
    release.send(()).expect("released");
    thread.drain().expect("drained");
    assert_eq!(*seen.lock().expect("seen"), ["first", "second", "idle"]);
}
