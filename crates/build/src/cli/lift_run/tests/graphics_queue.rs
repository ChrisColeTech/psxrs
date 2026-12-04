#![allow(clippy::expect_used)]
use std::sync::{Arc, Mutex};

use os::{GraphicsEvent, GuestAccess, RegistryError};

use super::Queue;

struct NoMemory;

impl GuestAccess for NoMemory {
    fn read(&self, _: u64, _: &mut [u8]) -> Result<(), RegistryError> {
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
}

/// Work is queued only once the os has attached its interrupts and the runner its memory;
/// until then everything runs at the call. Then the thread starts, off the caller's thread,
/// raises through the latest sink, and stops with the queue.
#[test]
fn queued_only_with_memory_and_interrupts() {
    let queue = Queue::default();
    assert!(queue.active().expect("active").is_none());
    queue.attach_memory(Arc::new(NoMemory));
    assert!(queue.active().expect("active").is_none());
    assert!(
        queue.other_thread().is_none(),
        "no thread starts before both"
    );
    let raised = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&raised);
    queue.attach_events(Arc::new(move |event| {
        sink.lock().expect("raised").push(event);
        Ok(())
    }));
    let active = queue.active().expect("active").expect("queued");
    let events = active.events;
    active
        .thread
        .push(Box::new(move || {
            events(GraphicsEvent::EndOfPipe { ident: 9 })
        }))
        .expect("queued");
    let thread = queue.other_thread().expect("started, and not this thread");
    thread.drain().expect("drained");
    assert_eq!(
        *raised.lock().expect("raised"),
        [GraphicsEvent::EndOfPipe { ident: 9 }]
    );
    queue.stop();
    let refused = thread.push(Box::new(|| Ok(()))).expect_err("stopped");
    assert_eq!(refused.kind, os::LIFECYCLE_STOP);
}
