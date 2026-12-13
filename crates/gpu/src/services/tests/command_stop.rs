//! Hold the active job (or its selected idle callback) across the actual stop transition.

use super::{Arc, CommandThread, Duration, Mutex, failure, job, mpsc};
use std::thread;

const LIMIT: Duration = Duration::from_secs(5);

fn receive<T>(rx: &mpsc::Receiver<T>) -> T {
    rx.recv_timeout(LIMIT).expect("command deadline")
}

// Relay the real join through the handle stop waits on. A returned stop alone doesn't
// distinguish worker success from a caught join error.
fn observed() -> (Arc<CommandThread>, mpsc::Receiver<bool>) {
    let commands = CommandThread::new().expect("thread");
    let (send, joined) = mpsc::channel();
    let mut slot = commands.worker.lock().expect("handle");
    let worker = slot.take().expect("worker");
    *slot = Some(thread::spawn(move || {
        let _ = send.send(worker.join().is_ok());
    }));
    drop(slot);
    (Arc::new(commands), joined)
}

fn stopping(commands: &Arc<CommandThread>) -> mpsc::Receiver<()> {
    // Announce from inside wait_while's predicate under the mutex. Stop must wake this
    // waiter even while the job and hence the join are still blocked.
    let (ready, waiting) = mpsc::channel();
    let (answer, answered) = mpsc::channel();
    let waiter = Arc::clone(commands);
    thread::spawn(move || {
        let result = waiter.wait_until(|q| {
            let _ = ready.send(());
            q.ended == q.queued
        });
        let _ = answer.send(result);
    });
    receive(&waiting);
    let (done, stopped) = mpsc::channel();
    let closer = Arc::clone(commands);
    thread::spawn(move || {
        closer.stop();
        let _ = done.send(());
    });
    assert_eq!(
        receive(&answered).expect_err("stop").kind,
        os::LIFECYCLE_STOP
    );
    assert!(matches!(stopped.try_recv(), Err(mpsc::TryRecvError::Empty)));
    assert_eq!(
        commands.wait_ahead(0).expect_err("stop").kind,
        os::LIFECYCLE_STOP
    );
    stopped
}

fn run(frame: bool, queued: bool, fail: bool, selected: bool) {
    let (commands, joined) = observed();
    let (started, running) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let (report, reports) = mpsc::channel();
    commands.on_failure(Box::new(move |error| {
        report.send(error.clone()).expect("report");
    }));
    let gate = Mutex::new(gate);
    let hold = move || {
        started.send(()).expect("running");
        receive(&gate.lock().expect("gate"));
        if fail { Err(failure("active")) } else { Ok(()) }
    };
    let (mark, marks) = mpsc::channel();
    let active = if selected {
        commands.on_idle(Box::new(move || {
            mark.send("idle").expect("idle");
            hold()?;
            mark.send("land").expect("land");
            mark.send("event").expect("event");
            Ok(())
        }));
        job(|| Ok(()))
    } else {
        commands.on_idle(Box::new(move || {
            mark.send("idle").expect("idle");
            Ok(())
        }));
        job(hold)
    };
    if frame {
        commands.push_frame(active)
    } else {
        commands.push(active)
    }
    .expect("active");
    receive(&running);
    let total = if queued {
        commands
            .push(job(|| Err(failure("discarded plain"))))
            .expect("plain");
        commands
            .push_frame(job(|| Err(failure("discarded frame"))))
            .expect("frame");
        3
    } else {
        1
    };
    let stopped = stopping(&commands);
    let during = {
        let q = commands.shared.lock().expect("queue");
        assert!(q.stopped && q.running && q.jobs.is_empty());
        assert_eq!((q.queued, q.ended), (total, total - 1));
        q.frames
    };
    release.send(()).expect("release");
    receive(&stopped);
    let clean = joined.try_recv().expect("stop joined the worker");
    let after = commands
        .shared
        .lock()
        .map(|q| (q.frames, q.running, q.ended));
    commands.stop();
    assert_eq!(
        (during, clean, after),
        (usize::from(frame), true, Ok((0, false, total))),
        "frame={frame} queued={queued} fail={fail} selected={selected}"
    );
    let expected = match (selected, fail) {
        (true, false) => vec!["idle", "land", "event"],
        (true, true) => vec!["idle"],
        _ => vec![],
    };
    assert_eq!(marks.try_iter().collect::<Vec<_>>(), expected);
    let errors = reports.try_iter().collect::<Vec<_>>();
    let refused = commands.push(job(|| Ok(()))).expect_err("closed");
    if fail {
        assert_eq!(errors, [failure("active")]);
        assert_eq!(refused, failure("active"));
    } else {
        assert!(errors.is_empty());
        assert_eq!(refused.kind, os::LIFECYCLE_STOP);
    }
    assert_eq!(commands.drain(), Err(refused.clone()));
    assert_eq!(commands.wait_ahead(0), Err(refused));
}

#[test]
fn running_frame_survives_stop() {
    for queued in [true, false] {
        for fail in [false, true] {
            run(true, queued, fail, false);
        }
    }
}

#[test]
fn stop_drops_queued_jobs_without_selecting_idle() {
    for queued in [true, false] {
        for fail in [true, false] {
            run(false, queued, fail, false);
        }
    }
}

#[test]
fn selected_idle_finishes_before_join_and_can_fail() {
    for fail in [false, true] {
        for queued in [false, true] {
            run(false, queued, fail, true);
            run(true, queued, fail, true);
        }
    }
}

// No competing locker: the job is gated on stop, or the worker itself discards on
// failure. The test doesn't touch the queue until the probe has reported.
struct Probe(Arc<CommandThread>, mpsc::Sender<bool>);

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = self.1.send(self.0.shared.queue.try_lock().is_ok());
    }
}

fn disposal(stop: bool) {
    let (commands, joined) = observed();
    let (release, gate) = mpsc::channel();
    let (started, running) = mpsc::channel();
    commands
        .push(job(move || {
            started.send(()).expect("started");
            receive(&gate);
            Err(failure("first"))
        }))
        .expect("active");
    receive(&running);
    let (send, dropped) = mpsc::channel();
    let probe = Probe(Arc::clone(&commands), send);
    commands
        .push_frame(job(move || {
            drop(probe);
            Err(failure("second"))
        }))
        .expect("queued");
    let closer = Arc::clone(&commands);
    let (done, stopped) = mpsc::channel();
    let close = move || {
        closer.stop();
        let _ = done.send(());
    };
    let unlocked = if stop {
        thread::spawn(close);
        let unlocked = receive(&dropped);
        release.send(()).expect("release");
        unlocked
    } else {
        release.send(()).expect("release");
        let unlocked = receive(&dropped);
        thread::spawn(close);
        unlocked
    };
    receive(&stopped);
    assert!(receive(&joined));
    assert_eq!(commands.drain(), Err(failure("first")));
    assert!(unlocked, "queued capture dropped under queue lock");
}

#[test]
fn stop_disposes_unlocked() {
    disposal(true);
}

#[test]
fn failure_disposes_unlocked() {
    disposal(false);
}
