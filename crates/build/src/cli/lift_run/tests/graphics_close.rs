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
    graphics.attach_memory(Arc::new(NoMemory));
    graphics.queue.attach_events(Arc::new(|_| Ok(())));
    let active = graphics.queue.active().unwrap().unwrap();
    let (asking, answered) = std::sync::mpsc::channel();
    let (starting, started) = std::sync::mpsc::channel();
    let inside = graphics.clone();
    let job = move || {
        starting.send(()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        asking
            .send(inside.host().err().map(|error| error.kind))
            .unwrap();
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
        Some(os::LIFECYCLE_STOP)
    );
    assert!(graphics.host.get().is_none());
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
