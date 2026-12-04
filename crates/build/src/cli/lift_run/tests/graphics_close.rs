use super::*;

#[test]
fn closing_before_first_graphics_call_never_creates_a_device_or_surface() {
    let graphics = create(Some(-1));
    graphics.close_window().unwrap();
    assert_eq!(graphics.host().err().unwrap().kind, os::LIFECYCLE_STOP);
    assert!(graphics.host.get().is_none());
    graphics.close_window().unwrap();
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
