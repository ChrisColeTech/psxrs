#![allow(clippy::expect_used)]
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use os::RegistryError;

use super::Sent;
use crate::services::command_thread::CommandThread;
use crate::services::completion::{Completion, Done};

fn sent(thread: &Arc<CommandThread>) -> Arc<Sent> {
    Arc::new(Sent {
        thread: Arc::clone(thread),
        done: Mutex::new(None),
        trace: None,
    })
}

/// A batch's `Done` waits for the queue to send it: a wait before the send returns only once
/// the queue has reached it.
#[test]
fn a_queued_batch_is_waited_for_once_sent() {
    let thread = Arc::new(CommandThread::new().expect("thread"));
    let batch = sent(&thread);
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let answer = Arc::clone(&batch);
    thread
        .push(Box::new(move || {
            gate.lock().expect("gate").recv().expect("released");
            *answer.done.lock().expect("done") = Some(None);
            Ok(())
        }))
        .expect("queued");
    let done = Done::new(batch, 0);
    let (finished, waited) = mpsc::channel();
    std::thread::spawn(move || finished.send(done.wait()).expect("sent"));
    let short = std::time::Duration::from_millis(100);
    assert!(waited.recv_timeout(short).is_err(), "not sent yet");
    release.send(()).expect("release");
    let long = std::time::Duration::from_secs(5);
    waited
        .recv_timeout(long)
        .expect("waited")
        .expect("sent and done");
}

/// A queue that fails before the send answers the batch's wait with that failure.
#[test]
fn a_batch_the_queue_never_sent_answers_its_failure() {
    let thread = Arc::new(CommandThread::new().expect("thread"));
    let batch = sent(&thread);
    thread
        .push(Box::new(|| {
            Err(RegistryError::new("gpu", "record", "it failed"))
        }))
        .expect("queued");
    let error = batch.wait(0).expect_err("failed");
    assert!(error.to_string().contains("it failed"), "{error}");
}
