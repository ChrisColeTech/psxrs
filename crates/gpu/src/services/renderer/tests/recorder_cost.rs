//! Exercise actual enqueue, publication, drain, proof and device acquisition
//! with a CPU mutex in place of a device. No timing thresholds.

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use super::{CommandThread, Error, Probe, Sent, acquire};
use crate::constants::opcodes::DISPATCH_DIRECT;
use crate::services::completion::{Completion, Done};
use crate::services::measured::dispatch_cost::recorder_cost::{self, mode};
use crate::services::measured::dispatch_cost::{Part, before, resolve, scope};
use crate::services::measured::{packet, submit, take_measures};
use os::RegistryError;

#[path = "recorder_cost_accounting.rs"]
mod accounting;
#[path = "recorder_cost_errors.rs"]
mod errors;

const LIMIT: Duration = Duration::from_secs(5);

fn field(line: &str, key: &str) -> u128 {
    line.split_whitespace()
        .filter_map(|word| word.split_once('='))
        .find(|(name, _)| *name == key)
        .unwrap()
        .1
        .parse()
        .unwrap()
}

fn sum(line: &str, fields: &str) -> u128 {
    fields.split_whitespace().map(|key| field(line, key)).sum()
}

fn check(lines: &[String], source: &str) -> String {
    let (parent, key) = if source == "device" {
        ("dispatch-before v=1 total", "device_ns")
    } else {
        ("dispatch-resolve v=1 total", "sent_ns")
    };
    let prefix = format!("recorder-cost v=1 source={source} total");
    let row = |name: &str| lines.iter().find(|s| s.starts_with(name)).unwrap();
    let line = row(&prefix);
    let ns = field(row(parent), key);
    assert_eq!(field(line, "parent_ns"), ns);
    assert_eq!(field(line, "invalid"), 0);
    assert_eq!(
        sum(
            line,
            "quiet_ns lock_ns ready_ns miss_check_ns drain_ns residual_ns"
        ),
        ns
    );
    assert_eq!(
        sum(
            line,
            "prefix_ns service_ns publication_to_end_ns later_ns return_ns unknown_ns unmatched_ns"
        ),
        field(line, "drain_ns")
    );
    line.clone()
}

fn measure(source: &str, work: impl FnOnce() -> Result<(), Error>, ok: bool) -> String {
    let submission = submit();
    let result = packet(DISPATCH_DIRECT, &[1; 3], work);
    assert_eq!(result.is_ok(), ok, "{result:?}");
    drop(submission);
    check(&take_measures(), source)
}

fn proof(work: impl FnOnce() -> Result<(), Error>, ok: bool) -> String {
    measure(
        "sent",
        || {
            let _scope = scope(Part::Resolve);
            let mut lane = resolve::Lane::start();
            lane.next(resolve::Step::Land);
            resolve::sent(work)
        },
        ok,
    )
}

fn device(
    sent: &Sent,
    lock: &Mutex<()>,
    quiet: impl FnOnce() -> Result<(), Error>,
    ok: bool,
) -> String {
    measure(
        "device",
        || {
            let _scope = scope(Part::Before);
            let mut parent = before::Probe::start();
            parent.checked(false, true);
            parent.sent(true);
            let probe = Probe::new(&sent.trace, false);
            let result = acquire(&sent.thread, lock, quiet, probe).map(drop);
            parent.device(result.is_ok());
            result
        },
        ok,
    )
}

fn wait_for_watch(thread: &CommandThread) {
    let start = Instant::now();
    while !thread.watching() {
        assert!(start.elapsed() < LIMIT);
        std::thread::yield_now();
    }
}

fn prefix(thread: &CommandThread) -> mpsc::Sender<()> {
    let (release, gate) = mpsc::channel();
    thread
        .push(Box::new(move || {
            gate.recv_timeout(LIMIT).unwrap();
            Ok(())
        }))
        .unwrap();
    release
}

#[test]
fn backlog_target_later_job_and_arrival_after_snapshot_are_distinct() {
    let _mode = mode();
    for sent_path in [true, false] {
        let thread = Arc::new(CommandThread::new().unwrap());
        let release = prefix(&thread);
        let sent = Sent::enqueue(&thread, |answer| {
            std::thread::sleep(Duration::from_millis(1));
            answer.publish(None);
            Ok(())
        })
        .unwrap();
        assert_eq!(sent.trace.as_ref().unwrap().ticket.get(), Some(&Some(2)));
        thread
            .push(Box::new(|| {
                std::thread::sleep(Duration::from_millis(1));
                Ok(())
            }))
            .unwrap();
        let queue = thread.clone();
        let coordinator = std::thread::spawn(move || {
            wait_for_watch(&queue);
            // This fourth job cannot end until the measured drain returns.
            let fourth = prefix(&queue);
            release.send(()).unwrap();
            fourth
        });
        let line = if sent_path {
            proof(|| sent.sent(0), true)
        } else {
            device(&sent, &Mutex::new(()), || Ok(()), true)
        };
        coordinator.join().unwrap().send(()).unwrap();
        thread.drain().unwrap();
        for key in [
            "joined",
            "ahead",
            "later_queued",
            "with_later",
            "later_pending",
            "later_jobs",
            "target_ends",
            "snapshot_ends",
        ] {
            assert_eq!(field(&line, key), 1, "{line}");
        }
        assert_eq!(field(&line, "beyond_snapshot"), 0);
        assert_eq!(field(&line, "miss"), u128::from(sent_path));
        for key in ["prefix_ns", "service_ns", "later_ns"] {
            assert!(field(&line, key) > 0, "{line}");
        }
    }
}

#[test]
fn publication_before_worker_end_is_ready_even_for_empty_and_composed_proofs() {
    let _mode = mode();
    let thread = Arc::new(CommandThread::new().unwrap());
    let (published, signal) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let sent = Sent::enqueue(&thread, move |answer| {
        answer.publish(None);
        published.send(()).unwrap();
        gate.recv_timeout(LIMIT).unwrap();
        Ok(())
    })
    .unwrap();
    signal.recv_timeout(LIMIT).unwrap();
    let done = Done::new(sent.clone(), 0);
    let both = done.clone().after(done);
    let line = proof(|| recorder_cost::proof(&both), true);
    release.send(()).unwrap();
    thread.drain().unwrap();
    for (key, count) in [
        ("parents", 1),
        ("composed", 1),
        ("calls", 2),
        ("repeated", 1),
        ("ready", 2),
        ("drains", 0),
        ("no_recorder", 0),
    ] {
        assert_eq!(field(&line, key), count, "{line}");
    }
    let device = device(&sent, &Mutex::new(()), || Ok(()), true);
    assert_eq!(field(&device, "already_ended"), 1);
    assert_eq!(field(&device, "snapshot_done"), 1);
    assert_eq!(field(&device, "unknown_ns"), field(&device, "drain_ns"));
}

#[test]
fn inline_send_has_no_ticket_and_no_inferred_service() {
    let _mode = mode();
    let thread = Arc::new(CommandThread::new().unwrap());
    let queue = thread.clone();
    let (tx, rx) = mpsc::channel();
    thread
        .push(Box::new(move || {
            let sent = Sent::enqueue(&queue, |answer| {
                answer.publish(None);
                Ok(())
            })?;
            tx.send(device(&sent, &Mutex::new(()), || Ok(()), true))
                .unwrap();
            Ok(())
        }))
        .unwrap();
    let line = rx.recv_timeout(LIMIT).unwrap();
    thread.drain().unwrap();
    assert_eq!(field(&line, "inline_drain"), 1);
    assert_eq!(field(&line, "inline_send"), 1);
    assert_eq!(field(&line, "ticketed"), 0);
    assert_eq!(field(&line, "joined"), 0);
}
