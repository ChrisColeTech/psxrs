use super::*;

#[test]
fn closing_before_first_graphics_call_never_creates_a_device_or_surface() {
    let graphics = create(Some(-1));
    graphics.close_window().unwrap();
    assert_eq!(graphics.host().err().unwrap().kind, os::LIFECYCLE_STOP);
    assert!(graphics.host.get().is_none());
    graphics.close_window().unwrap();
}

/// A queued job that asks for the device while the window closes is answered as closed: the
/// close doesn't hold its lock while it waits for the job (PS5 buffers ask from the thread).
#[test]
fn closing_waits_for_a_job_that_asks_for_the_device() {
    let graphics = create(Some(-1));
    let registry = Arc::new(os::Registry::default());
    graphics.stop_registry_on_close(&registry);
    graphics.attach_memory(Arc::new(NoMemory));
    graphics.queue.attach_events(Arc::new(|_| Ok(())));
    let active = graphics.queue.active().unwrap().unwrap();
    let (asking, answered) = std::sync::mpsc::channel();
    let (starting, started) = std::sync::mpsc::channel();
    let inside = graphics.clone();
    let job = move || {
        starting.send(()).unwrap();
        // Ask only once the close has begun: a fixed sleep raced it on a slow CI runner, which
        // then asked for a real device (and, with none there, was answered "gpu").
        let begun = std::time::Instant::now();
        while !*inside.closing.lock().unwrap() {
            assert!(
                begun.elapsed() < std::time::Duration::from_secs(10),
                "the close began"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let error = inside.host().err().map(|error| error.kind);
        // A stopped import can end main immediately, while close still waits on this job.
        asking.send((error, registry.lifecycle_stopped())).unwrap();
        Ok(())
    };
    active.thread.push(Box::new(job)).unwrap();
    // A close drops queued jobs that haven't started: this one is running first.
    let wait = std::time::Duration::from_secs(10);
    started.recv_timeout(wait).expect("the job started");
    let closing = graphics.clone();
    let (closed, done) = std::sync::mpsc::channel();
    std::thread::spawn(move || closed.send(closing.close_window()).unwrap());
    assert_eq!(done.recv_timeout(wait).expect("closed in time"), Ok(()));
    assert_eq!(
        answered.recv_timeout(wait).unwrap(),
        (Some(os::LIFECYCLE_STOP), true)
    );
    assert!(graphics.host.get().is_none());
}

/// A close breaks the run's blocked waits once, whether the stop was set before the close or
/// after it (a window closed before the registry existed).
#[test]
fn closing_runs_the_wait_stop_once_whenever_it_was_set() {
    use std::sync::atomic::{AtomicU32, Ordering};
    let counted = |count: &Arc<AtomicU32>| -> close_stop::Stop {
        let count = Arc::clone(count);
        Box::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        })
    };
    let before = Arc::new(AtomicU32::new(0));
    let graphics = create(Some(-1));
    graphics.stop_on_close(counted(&before));
    assert_eq!(before.load(Ordering::SeqCst), 0);
    graphics.close_window().unwrap();
    graphics.close_window().unwrap();
    assert_eq!(before.load(Ordering::SeqCst), 1);
    let after = Arc::new(AtomicU32::new(0));
    graphics.stop_on_close(counted(&after));
    assert_eq!(after.load(Ordering::SeqCst), 1);
}

struct NoMemory;

impl GuestAccess for NoMemory {
    fn read(&self, _: u64, _: &mut [u8]) -> Result<(), RegistryError> {
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
}

#[test]
fn poisoned_graphics_lifecycle_lock_is_not_requested_close() {
    let graphics = create(Some(-1));
    let poisoned = graphics.clone();
    assert!(
        std::thread::spawn(move || {
            let _held = poisoned.closing.lock().unwrap();
            panic!("injected lifecycle poison");
        })
        .join()
        .is_err()
    );
    assert_eq!(graphics.host().err().unwrap().kind, "gpu");
    assert!(graphics.close_window().is_err());
    assert!(graphics.host.get().is_none());
}
